use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/windows/standby.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ico_path = manifest_dir.join("packaging/windows/standby.ico");
    let ico_bytes = fs::read(&ico_path)
        .unwrap_or_else(|e| panic!("无法读取 Windows 图标文件 {}: {e}", ico_path.display()));

    let res_bytes = build_icon_res(&ico_bytes).expect("解析 standby.ico 生成 Win32 资源失败");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let res_path = out_dir.join("standby.res");
    fs::write(&res_path, res_bytes).expect("写入 standby.res 失败");

    println!("cargo:rustc-link-arg-bin=standby={}", res_path.display());
}

fn read_u16_le(buf: &[u8], off: usize) -> Result<u16, String> {
    let slice = buf
        .get(off..off + 2)
        .ok_or_else(|| "ICO 文件长度不足".to_string())?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(buf: &[u8], off: usize) -> Result<u32, String> {
    let slice = buf
        .get(off..off + 4)
        .ok_or_else(|| "ICO 文件长度不足".to_string())?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn write_res_entry(out: &mut Vec<u8>, res_type: u16, res_id: u16, data: &[u8]) {
    let data_size = data.len() as u32;
    let header_size: u32 = 32;
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&header_size.to_le_bytes());
    // Type: ordinal
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    // Name: ordinal
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_id.to_le_bytes());
    // DataVersion, MemoryFlags, LanguageId, Version, Characteristics
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0x1030u16.to_le_bytes());
    out.extend_from_slice(&0x0409u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn build_icon_res(ico: &[u8]) -> Result<Vec<u8>, String> {
    if ico.len() < 6 {
        return Err("ICO 文件头不完整".to_string());
    }
    let reserved = read_u16_le(ico, 0)?;
    let icon_type = read_u16_le(ico, 2)?;
    let count = read_u16_le(ico, 4)?;
    if reserved != 0 || icon_type != 1 || count == 0 {
        return Err("无效的 ICO 文件头".to_string());
    }

    let mut res = Vec::with_capacity(ico.len() + 256);
    // Win32 .res 文件必需的 32 字节空头
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&32u32.to_le_bytes());
    res.extend_from_slice(&0xFFFFu16.to_le_bytes());
    res.extend_from_slice(&0u16.to_le_bytes());
    res.extend_from_slice(&0xFFFFu16.to_le_bytes());
    res.extend_from_slice(&0u16.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&0u16.to_le_bytes());
    res.extend_from_slice(&0u16.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes());

    let mut group_icon = Vec::with_capacity(6 + (count as usize) * 14);
    group_icon.extend_from_slice(&0u16.to_le_bytes()); // idReserved
    group_icon.extend_from_slice(&1u16.to_le_bytes()); // idType = ICON
    group_icon.extend_from_slice(&count.to_le_bytes()); // idCount

    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;

    for i in 0..count {
        let entry_off = 6 + (i as usize) * 16;
        if entry_off + 16 > ico.len() {
            return Err("ICO 目录项越界".to_string());
        }
        let width = ico[entry_off];
        let height = ico[entry_off + 1];
        let color_count = ico[entry_off + 2];
        let reserved_b = ico[entry_off + 3];
        let planes = read_u16_le(ico, entry_off + 4)?;
        let bit_count = read_u16_le(ico, entry_off + 6)?;
        let bytes_in_res = read_u32_le(ico, entry_off + 8)?;
        let image_offset = read_u32_le(ico, entry_off + 12)?;

        let start = image_offset as usize;
        let end = start
            .checked_add(bytes_in_res as usize)
            .ok_or_else(|| "ICO 图像偏移溢出".to_string())?;
        let img = ico
            .get(start..end)
            .ok_or_else(|| "ICO 图像数据越界".to_string())?;

        let icon_id = i + 1;
        write_res_entry(&mut res, RT_ICON, icon_id, img);

        group_icon.push(width);
        group_icon.push(height);
        group_icon.push(color_count);
        group_icon.push(reserved_b);
        group_icon.extend_from_slice(&planes.to_le_bytes());
        group_icon.extend_from_slice(&bit_count.to_le_bytes());
        group_icon.extend_from_slice(&bytes_in_res.to_le_bytes());
        group_icon.extend_from_slice(&icon_id.to_le_bytes());
    }

    // GPUI Windows 端通过 LoadImageW(module, PCWSTR(1), IMAGE_ICON, ...) 加载 ID = 1 的图标组
    write_res_entry(&mut res, RT_GROUP_ICON, 1, &group_icon);

    Ok(res)
}
