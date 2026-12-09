use crate::config::AppConfig;
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Working,
    PreBreak,
    Resting,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionEvent {
    None,
    EnterPreBreak,
    LeavePreBreak,
    EnterResting,
    LeaveResting,
}

#[derive(Debug, Clone)]
pub struct TimerEngine {
    phase: Phase,
    remaining: Duration,
    total_phase_duration: Duration,
    last_tick_instant: Instant,
    last_tick_wall: SystemTime,
}

impl TimerEngine {
    pub fn new(config: &AppConfig) -> Self {
        Self::new_at(config, Instant::now(), SystemTime::now())
    }

    pub fn new_at(config: &AppConfig, now_instant: Instant, now_wall: SystemTime) -> Self {
        let work = config.work_duration();
        Self {
            phase: Phase::Working,
            remaining: work,
            total_phase_duration: work,
            last_tick_instant: now_instant,
            last_tick_wall: now_wall,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn remaining_secs_ceil(&self) -> u64 {
        let secs = self.remaining.as_secs();
        if self.remaining.subsec_nanos() > 0 {
            secs + 1
        } else {
            secs
        }
    }

    /// 返回当前阶段已完成进度（0.0 ~ 1.0）
    pub fn progress(&self) -> f32 {
        let total = self.total_phase_duration.as_secs_f32();
        if total <= 0.0 {
            return 1.0;
        }
        let elapsed = (total - self.remaining.as_secs_f32()).clamp(0.0, total);
        (elapsed / total).clamp(0.0, 1.0)
    }

    pub fn is_resting(&self) -> bool {
        self.phase == Phase::Resting
    }

    pub fn is_paused(&self) -> bool {
        self.phase == Phase::Paused
    }

    pub fn status_text(&self) -> String {
        let secs = self.remaining_secs_ceil();
        let formatted = format_mm_ss(secs);
        match self.phase {
            Phase::Working => format!("工作中 · 剩余 {formatted}"),
            Phase::PreBreak => format!("即将休息 · {secs} 秒"),
            Phase::Resting => format!("强制休息中 · 剩余 {formatted}"),
            Phase::Paused => format!("已暂停 · 剩余 {formatted}"),
        }
    }

    /// 推进一次时钟滴答，处理休眠跳变与键鼠空闲智能重置
    pub fn tick(
        &mut self,
        now_instant: Instant,
        now_wall: SystemTime,
        idle_secs: u64,
        config: &AppConfig,
    ) -> TransitionEvent {
        let mono_dt = now_instant.saturating_duration_since(self.last_tick_instant);
        let wall_dt = now_wall
            .duration_since(self.last_tick_wall)
            .unwrap_or(mono_dt);

        self.last_tick_instant = now_instant;
        self.last_tick_wall = now_wall;

        let sleep_threshold = Duration::from_secs(5);
        let sleep_gap = if wall_dt > mono_dt.saturating_add(sleep_threshold) {
            Some(wall_dt.saturating_sub(mono_dt))
        } else {
            None
        };

        let rest_duration = config.rest_duration();
        let work_duration = config.work_duration();

        match self.phase {
            Phase::Paused => TransitionEvent::None,
            Phase::Working => {
                // 休眠或长时间无操作达到休息时长 -> 自动重置新一轮工作计时
                if let Some(gap) = sleep_gap {
                    if gap >= rest_duration {
                        self.reset_to_working(work_duration);
                    }
                    // 短时休眠则冻结本次间隔，不扣除工作时间
                    return TransitionEvent::None;
                }

                if idle_secs >= rest_duration.as_secs() {
                    self.reset_to_working(work_duration);
                    return TransitionEvent::None;
                }

                if mono_dt >= self.remaining {
                    let pre_break = config.pre_break_duration();
                    self.phase = Phase::PreBreak;
                    self.remaining = pre_break;
                    self.total_phase_duration = pre_break;
                    TransitionEvent::EnterPreBreak
                } else {
                    self.remaining -= mono_dt;
                    TransitionEvent::None
                }
            }
            Phase::PreBreak => {
                if let Some(gap) = sleep_gap {
                    if gap >= rest_duration {
                        self.reset_to_working(work_duration);
                        return TransitionEvent::LeavePreBreak;
                    }
                    return TransitionEvent::None;
                }

                if mono_dt >= self.remaining {
                    self.phase = Phase::Resting;
                    self.remaining = rest_duration;
                    self.total_phase_duration = rest_duration;
                    TransitionEvent::EnterResting
                } else {
                    self.remaining -= mono_dt;
                    TransitionEvent::None
                }
            }
            Phase::Resting => {
                // 休息期间即使合盖休眠也按真实墙钟推进，确保醒来后正确解锁
                let effective_dt = wall_dt.max(mono_dt);
                if effective_dt >= self.remaining {
                    self.reset_to_working(work_duration);
                    TransitionEvent::LeaveResting
                } else {
                    self.remaining -= effective_dt;
                    TransitionEvent::None
                }
            }
        }
    }

    /// 立即进入强制休息（休息中调用无效）
    pub fn start_rest_now(&mut self, config: &AppConfig) -> TransitionEvent {
        if self.phase == Phase::Resting {
            return TransitionEvent::None;
        }
        let rest_duration = config.rest_duration();
        self.phase = Phase::Resting;
        self.remaining = rest_duration;
        self.total_phase_duration = rest_duration;
        self.last_tick_instant = Instant::now();
        self.last_tick_wall = SystemTime::now();
        TransitionEvent::EnterResting
    }

    /// 暂停或恢复计时（强制休息期间彻底禁用；预倒计时期间允许暂停以临时中止预警）
    pub fn toggle_pause(&mut self, config: &AppConfig) -> TransitionEvent {
        match self.phase {
            Phase::Resting => TransitionEvent::None,
            Phase::Working => {
                self.phase = Phase::Paused;
                TransitionEvent::None
            }
            Phase::PreBreak => {
                // 预倒计时期间暂停：中止本次预警，恢复后保留 1 分钟安全缓冲（不超过工作总时长）
                self.phase = Phase::Paused;
                let buffer = Duration::from_secs(60).min(config.work_duration());
                self.remaining = buffer;
                self.total_phase_duration = config.work_duration();
                TransitionEvent::LeavePreBreak
            }
            Phase::Paused => {
                self.phase = Phase::Working;
                self.last_tick_instant = Instant::now();
                self.last_tick_wall = SystemTime::now();
                TransitionEvent::None
            }
        }
    }

    /// 配置变更时同步调整当前阶段上限
    pub fn apply_config_update(&mut self, config: &AppConfig) {
        match self.phase {
            Phase::Working | Phase::Paused => {
                let work = config.work_duration();
                self.total_phase_duration = work;
                if self.remaining > work {
                    self.remaining = work;
                }
            }
            Phase::PreBreak => {
                let pre = config.pre_break_duration();
                self.total_phase_duration = pre;
                if self.remaining > pre {
                    self.remaining = pre;
                }
            }
            Phase::Resting => {
                // 强制休息期间不允许通过修改配置缩短当前休息
            }
        }
    }

    fn reset_to_working(&mut self, work_duration: Duration) {
        self.phase = Phase::Working;
        self.remaining = work_duration;
        self.total_phase_duration = work_duration;
    }
}

pub fn format_mm_ss(total_secs: u64) -> String {
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> AppConfig {
        AppConfig {
            work_minutes: 1,
            pre_break_seconds: 10,
            rest_minutes: 5,
            ..Default::default()
        }
    }

    #[test]
    fn full_cycle_working_to_pre_break_to_resting_to_working() {
        let cfg = test_config();
        let t0 = Instant::now();
        let w0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let mut engine = TimerEngine::new_at(&cfg, t0, w0);

        assert_eq!(engine.phase(), Phase::Working);
        assert_eq!(engine.remaining_secs_ceil(), 60);

        // 推进 60 秒 -> 进入 PreBreak
        let t1 = t0 + Duration::from_secs(60);
        let w1 = w0 + Duration::from_secs(60);
        assert_eq!(engine.tick(t1, w1, 0, &cfg), TransitionEvent::EnterPreBreak);
        assert_eq!(engine.phase(), Phase::PreBreak);
        assert_eq!(engine.remaining_secs_ceil(), 10);

        // 推进 10 秒 -> 进入 Resting
        let t2 = t1 + Duration::from_secs(10);
        let w2 = w1 + Duration::from_secs(10);
        assert_eq!(engine.tick(t2, w2, 0, &cfg), TransitionEvent::EnterResting);
        assert_eq!(engine.phase(), Phase::Resting);
        assert_eq!(engine.remaining_secs_ceil(), 300);

        // 强制休息期间无法暂停或重置
        assert_eq!(engine.toggle_pause(&cfg), TransitionEvent::None);
        assert_eq!(engine.phase(), Phase::Resting);

        // 推进 300 秒 -> 自动解锁回到 Working
        let t3 = t2 + Duration::from_secs(300);
        let w3 = w2 + Duration::from_secs(300);
        assert_eq!(engine.tick(t3, w3, 0, &cfg), TransitionEvent::LeaveResting);
        assert_eq!(engine.phase(), Phase::Working);
        assert_eq!(engine.remaining_secs_ceil(), 60);
    }

    #[test]
    fn pre_break_can_be_paused_and_aborted() {
        let cfg = test_config();
        let t0 = Instant::now();
        let w0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let mut engine = TimerEngine::new_at(&cfg, t0, w0);

        let t1 = t0 + Duration::from_secs(60);
        let w1 = w0 + Duration::from_secs(60);
        assert_eq!(engine.tick(t1, w1, 0, &cfg), TransitionEvent::EnterPreBreak);

        // 预倒计时期间点击暂停 -> 中止预警并进入 Paused
        assert_eq!(engine.toggle_pause(&cfg), TransitionEvent::LeavePreBreak);
        assert_eq!(engine.phase(), Phase::Paused);

        // 恢复后回到 Working
        assert_eq!(engine.toggle_pause(&cfg), TransitionEvent::None);
        assert_eq!(engine.phase(), Phase::Working);
    }

    #[test]
    fn idle_and_sleep_smart_reset() {
        let cfg = test_config();
        let t0 = Instant::now();
        let w0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let mut engine = TimerEngine::new_at(&cfg, t0, w0);

        // 工作 30 秒
        let t1 = t0 + Duration::from_secs(30);
        let w1 = w0 + Duration::from_secs(30);
        assert_eq!(engine.tick(t1, w1, 0, &cfg), TransitionEvent::None);
        assert_eq!(engine.remaining_secs_ceil(), 30);

        // 短时休眠 2 分钟（小于 5 分钟休息时长）-> 冻结，剩余仍是 30 秒
        let t2 = t1 + Duration::from_secs(1);
        let w2 = w1 + Duration::from_secs(121);
        assert_eq!(engine.tick(t2, w2, 0, &cfg), TransitionEvent::None);
        assert_eq!(engine.remaining_secs_ceil(), 30);

        // 长时休眠 6 分钟（>= 5 分钟休息时长）-> 智能重置为完整 60 秒
        let t3 = t2 + Duration::from_secs(1);
        let w3 = w2 + Duration::from_secs(361);
        assert_eq!(engine.tick(t3, w3, 0, &cfg), TransitionEvent::None);
        assert_eq!(engine.remaining_secs_ceil(), 60);

        // 再工作 20 秒后，键鼠空闲达到 300 秒 -> 智能重置为完整 60 秒
        let t4 = t3 + Duration::from_secs(20);
        let w4 = w3 + Duration::from_secs(20);
        assert_eq!(engine.tick(t4, w4, 0, &cfg), TransitionEvent::None);
        assert_eq!(engine.remaining_secs_ceil(), 40);

        let t5 = t4 + Duration::from_secs(1);
        let w5 = w4 + Duration::from_secs(1);
        assert_eq!(engine.tick(t5, w5, 300, &cfg), TransitionEvent::None);
        assert_eq!(engine.remaining_secs_ceil(), 60);
    }
}
