//! Verifies Windows executable resources (`ICON`, `VERSIONINFO`, and `RT_MANIFEST`) on the
//! linked `stremio-lightning.exe` binary.

const RT_ICON: u32 = 3;
const RT_GROUP_ICON: u32 = 14;
const RT_VERSION: u32 = 16;
const RT_MANIFEST: u32 = 24;

#[derive(Clone, Copy)]
struct Section {
    virtual_size: u32,
    virtual_address: u32,
    raw_size: u32,
    raw_ptr: u32,
}

fn u16_le(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn rva_to_raw(sections: &[Section], rva: u32) -> Option<usize> {
    sections.iter().find_map(|sec| {
        let span = sec.virtual_size.max(sec.raw_size);
        (rva >= sec.virtual_address && rva < sec.virtual_address.saturating_add(span))
            .then(|| (sec.raw_ptr + (rva - sec.virtual_address)) as usize)
    })
}

fn extract_resources(pe: &[u8]) -> Vec<(u32, Vec<u8>)> {
    assert_eq!(&pe[0..2], b"MZ");
    let pe_off = u32_le(pe, 0x3C) as usize;
    assert_eq!(&pe[pe_off..pe_off + 4], b"PE\0\0");

    let num_sections = u16_le(pe, pe_off + 6) as usize;
    let opt_size = u16_le(pe, pe_off + 20) as usize;
    let opt_off = pe_off + 24;
    let magic = u16_le(pe, opt_off);
    let data_dir_off = opt_off + if magic == 0x20B { 112 } else { 96 };
    let rsrc_rva = u32_le(pe, data_dir_off + 2 * 8);
    assert_ne!(rsrc_rva, 0, "missing PE .rsrc data directory");

    let sec_off = opt_off + opt_size;
    let sections: Vec<Section> = (0..num_sections)
        .map(|i| {
            let s = sec_off + i * 40;
            Section {
                virtual_size: u32_le(pe, s + 8),
                virtual_address: u32_le(pe, s + 12),
                raw_size: u32_le(pe, s + 16),
                raw_ptr: u32_le(pe, s + 20),
            }
        })
        .collect();

    let rsrc_raw = rva_to_raw(&sections, rsrc_rva).expect("rsrc RVA maps to a section");
    let root_count = (u16_le(pe, rsrc_raw + 12) + u16_le(pe, rsrc_raw + 14)) as usize;
    let mut payloads = Vec::new();

    for i in 0..root_count {
        let entry = rsrc_raw + 16 + i * 8;
        let type_id = u32_le(pe, entry);
        let offset = u32_le(pe, entry + 4);
        if offset & 0x8000_0000 == 0 {
            continue;
        }
        let lvl1 = rsrc_raw + (offset & 0x7FFF_FFFF) as usize;
        let lvl1_count = (u16_le(pe, lvl1 + 12) + u16_le(pe, lvl1 + 14)) as usize;
        for j in 0..lvl1_count {
            let off2 = u32_le(pe, lvl1 + 16 + j * 8 + 4);
            if off2 & 0x8000_0000 == 0 {
                continue;
            }
            let lvl2 = rsrc_raw + (off2 & 0x7FFF_FFFF) as usize;
            let lvl2_count = (u16_le(pe, lvl2 + 12) + u16_le(pe, lvl2 + 14)) as usize;
            for k in 0..lvl2_count {
                let off3 = u32_le(pe, lvl2 + 16 + k * 8 + 4);
                if off3 & 0x8000_0000 != 0 {
                    continue;
                }
                let data_entry = rsrc_raw + off3 as usize;
                let data_rva = u32_le(pe, data_entry);
                let data_size = u32_le(pe, data_entry + 4) as usize;
                let data_raw = rva_to_raw(&sections, data_rva).expect("resource data RVA maps");
                payloads.push((type_id, pe[data_raw..data_raw + data_size].to_vec()));
            }
        }
    }
    payloads
}

#[test]
fn windows_executable_embeds_icon_version_and_manifest() {
    let exe_path = env!("CARGO_BIN_EXE_stremio-lightning");
    let pe = std::fs::read(exe_path).expect("compiled stremio-lightning.exe should exist");
    let resources = extract_resources(&pe);

    assert!(resources.iter().any(|(t, _)| *t == RT_ICON));
    assert!(resources.iter().any(|(t, _)| *t == RT_GROUP_ICON));

    let manifest_bytes = resources
        .iter()
        .find(|(t, _)| *t == RT_MANIFEST)
        .map(|(_, bytes)| bytes)
        .expect("RT_MANIFEST must be embedded");
    let manifest = std::str::from_utf8(manifest_bytes).expect("manifest should be UTF-8");
    assert!(manifest.contains("level=\"asInvoker\""));
    assert!(manifest.contains("PerMonitorV2, PerMonitor"));
    assert!(manifest.contains("<longPathAware xmlns=\"http://schemas.microsoft.com/SMI/2016/WindowsSettings\">true</longPathAware>"));
    assert!(manifest.contains("Microsoft.Windows.Common-Controls"));

    let version_bytes = resources
        .iter()
        .find(|(t, _)| *t == RT_VERSION)
        .map(|(_, bytes)| bytes)
        .expect("RT_VERSION must be embedded");
    let words: Vec<u16> = version_bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let version_text = String::from_utf16_lossy(&words);
    assert!(version_text.contains("FileDescription"));
    assert!(version_text.contains("ProductName"));
    assert!(version_text.contains("Stremio Lightning"));
    assert!(version_text.contains(env!("CARGO_PKG_VERSION")));
}
