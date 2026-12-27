// Shared build-time resource compiler for the Windows binaries.
// Included from build.rs with `include!`. It writes a COFF object with a
// `.rsrc` section holding the icon (RT_ICON + RT_GROUP_ICON) and the
// application manifest (RT_MANIFEST), so the GNU toolchain needs no windres.

use std::fs;
use std::path::{Path, PathBuf};

const RT_ICON: u32 = 3;
const RT_GROUP_ICON: u32 = 14;
const RT_VERSION: u32 = 16;
const RT_MANIFEST: u32 = 24;

#[derive(Clone)]
enum RsrcNode {
    Dir(Vec<(u32, RsrcNode)>),
    Data(Vec<u8>),
}

fn manifest_xml(description: &str, require_admin: bool, is_dll_like: bool) -> String {
    let level = if require_admin { "requireAdministrator" } else { "asInvoker" };
    let _ = is_dll_like;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="Miden.Launcher" version="1.0.0.0" processorArchitecture="amd64"/>
  <description>{description}</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="{level}" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/>
      <supportedOS Id="{{1f676c76-80e1-4239-95bb-83d0f6d0da78}}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
    </windowsSettings>
  </application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#
    )
}

fn utf16z(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 2 + 2);
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out.extend_from_slice(&[0, 0]);
    out
}

fn pad4(buf: &mut Vec<u8>) {
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}

/// One VS_VERSIONINFO block: 6-byte header, UTF-16 key, padded value, children.
fn version_block(key: &str, wtype: u16, value_len: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut body: Vec<u8> = vec![0; 6];
    body.extend_from_slice(&utf16z(key));
    pad4(&mut body);
    body.extend_from_slice(value);
    pad4(&mut body);
    for child in children {
        body.extend_from_slice(child);
    }
    pad4(&mut body);
    let len = body.len() as u16;
    body[0..2].copy_from_slice(&len.to_le_bytes());
    body[2..4].copy_from_slice(&value_len.to_le_bytes());
    body[4..6].copy_from_slice(&wtype.to_le_bytes());
    body
}

fn version_string(key: &str, value: &str) -> Vec<u8> {
    let words = (value.encode_utf16().count() + 1) as u16;
    version_block(key, 1, words, &utf16z(value), &[])
}

fn version_info(description: &str, product: &str, original_name: &str, version: &str) -> Vec<u8> {
    let parts: Vec<u32> = version.split('.').filter_map(|p| p.parse::<u32>().ok()).collect();
    let part = |i: usize| *parts.get(i).unwrap_or(&0);
    let ms = ((part(0) & 0xFFFF) << 16) | (part(1) & 0xFFFF);
    let ls = ((part(2) & 0xFFFF) << 16) | (part(3) & 0xFFFF);
    let fixed_words: [u32; 13] = [
        0xFEEF_04BD, // signature
        0x0001_0000, // struct version
        ms,          // file version MS
        ls,          // file version LS
        ms,          // product version MS
        ls,          // product version LS
        0x0000_003F, // flags mask
        0x0000_0000, // flags
        0x0004_0004, // VOS_NT_WINDOWS32
        0x0000_0001, // VFT_APP
        0x0000_0000, // subtype
        0x0000_0000, // date MS
        0x0000_0000, // date LS
    ];
    let mut fixed: Vec<u8> = Vec::with_capacity(52);
    for word in fixed_words {
        fixed.extend_from_slice(&word.to_le_bytes());
    }
    let strings = vec![
        version_string("Comments", "Made by @epufk (https://github.com/epufk)"),
        version_string("CompanyName", "@epufk"),
        version_string("FileDescription", description),
        version_string("FileVersion", version),
        version_string("InternalName", "Miden"),
        version_string("LegalCopyright", "Copyright (c) 2026 @epufk"),
        version_string("OriginalFilename", original_name),
        version_string("ProductName", product),
        version_string("ProductVersion", version),
    ];
    let table = version_block("040904B0", 1, 0, &[], &strings);
    let string_info = version_block("StringFileInfo", 1, 0, &[], &[table]);
    let translation = version_block("Translation", 0, 4, &[0x09, 0x04, 0xB0, 0x04], &[]);
    let var_info = version_block("VarFileInfo", 1, 0, &[], &[translation]);
    // The root block is binary data (wType 0) like the version resources Windows ships.
    version_block("VS_VERSION_INFO", 0, 52, &fixed, &[string_info, var_info])
}

fn emit_dir(
    buf: &mut Vec<u8>,
    entries: &[(u32, RsrcNode)],
    relocs: &mut Vec<(usize, usize)>,
    blobs: &mut Vec<Vec<u8>>,
) -> usize {
    let start = buf.len();
    // Header plus every entry first, so the table stays contiguous. Children
    // and data entries are appended after it and patched back in.
    buf.extend_from_slice(&[0u8; 16]);
    // Characteristics, TimeDateStamp stay zero. Major/MinorVersion zero.
    buf[start + 12..start + 14].copy_from_slice(&0u16.to_le_bytes()); // named entries
    buf[start + 14..start + 16].copy_from_slice(&(entries.len() as u16).to_le_bytes());
    let table = buf.len();
    for (id, _) in entries {
        buf.extend_from_slice(&id.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
    }
    for (index, (_, node)) in entries.iter().enumerate() {
        let entry_pos = table + index * 8;
        match node {
            RsrcNode::Dir(sub) => {
                let child = emit_dir(buf, sub, relocs, blobs);
                let value = 0x8000_0000u32 | (child as u32); // high bit: subdirectory
                buf[entry_pos + 4..entry_pos + 8].copy_from_slice(&value.to_le_bytes());
            }
            RsrcNode::Data(data) => {
                let blob_index = blobs.len();
                blobs.push(data.clone());
                let pos = buf.len();
                buf.extend_from_slice(&0u32.to_le_bytes()); // OffsetToData, filled by a relocation
                buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
                buf.extend_from_slice(&0u32.to_le_bytes()); // CodePage
                buf.extend_from_slice(&0u32.to_le_bytes()); // Reserved
                relocs.push((pos, blob_index));
                let value = pos as u32; // high bit clear: data entry
                buf[entry_pos + 4..entry_pos + 8].copy_from_slice(&value.to_le_bytes());
            }
        }
    }
    start
}

fn write_coff(path: &Path, section: &[u8], reloc_count: usize) {
    let mut relocs: Vec<(u32, u32, u16)> = Vec::with_capacity(reloc_count);
    // Relocation offsets are patched in by the caller through a side channel:
    // they live in the first `reloc_count * 4` bytes of the section trailer.
    let trailer_start = section.len() - reloc_count * 4;
    for i in 0..reloc_count {
        let p = trailer_start + i * 4;
        let vaddr = u32::from_le_bytes([section[p], section[p + 1], section[p + 2], section[p + 3]]);
        relocs.push((vaddr, 0, 3)); // IMAGE_REL_AMD64_ADDR32NB
    }
    relocs.sort_by_key(|r| r.0);
    let data = &section[..trailer_start];

    let header_size = 20 + 40;
    let raw_ptr = header_size as u32;
    let reloc_ptr = (raw_ptr as usize + data.len() + 3) & !3;
    let reloc_size = relocs.len() * 10;
    let sym_ptr = (reloc_ptr + reloc_size + 3) & !3;

    let mut out: Vec<u8> = Vec::with_capacity(sym_ptr + 40);
    // IMAGE_FILE_HEADER
    out.extend_from_slice(&0x8664u16.to_le_bytes()); // AMD64
    out.extend_from_slice(&1u16.to_le_bytes()); // one section
    out.extend_from_slice(&0u32.to_le_bytes()); // timestamp
    out.extend_from_slice(&(sym_ptr as u32).to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes()); // section symbol + one aux
    out.extend_from_slice(&0u16.to_le_bytes()); // optional header size
    out.extend_from_slice(&0u16.to_le_bytes()); // characteristics
    // IMAGE_SECTION_HEADER
    out.extend_from_slice(b".rsrc\0\0\0");
    out.extend_from_slice(&0u32.to_le_bytes()); // VirtualSize
    out.extend_from_slice(&0u32.to_le_bytes()); // VirtualAddress
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&raw_ptr.to_le_bytes());
    out.extend_from_slice(&(reloc_ptr as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // line numbers
    out.extend_from_slice(&(relocs.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0x4000_0040u32.to_le_bytes()); // initialized data, readable

    out.extend_from_slice(data);
    while out.len() < reloc_ptr {
        out.push(0);
    }
    for (vaddr, sym, ty) in &relocs {
        out.extend_from_slice(&vaddr.to_le_bytes());
        out.extend_from_slice(&sym.to_le_bytes());
        out.extend_from_slice(&ty.to_le_bytes());
    }
    while out.len() < sym_ptr {
        out.push(0);
    }
    // Symbol 0: section symbol, name ".rsrc", value 0, section 1, static, 1 aux.
    out.extend_from_slice(b".rsrc\0\0\0");
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1i16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.push(3);
    out.push(1);
    // Auxiliary section definition (18 bytes).
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&(relocs.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.push(0);
    out.extend_from_slice(&[0u8; 3]);

    fs::write(path, out).expect("write resource object");
}

fn build_windows_resources(root: &Path, description: &str, require_admin: bool, original_name: &str) {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let manifest = manifest_xml(description, require_admin, false).into_bytes();
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "1.0.0".to_string());

    let mut resources: Vec<(u32, u32, Vec<u8>)> = vec![
        (RT_VERSION, 1, version_info(description, "Miden", original_name, &version)),
        (RT_MANIFEST, 1, manifest),
    ];

    // Icon images and the group that ties them together.
    let ico_path = root.join("assets").join("miden.ico");
    println!("cargo:rerun-if-changed={}", ico_path.display());
    if let Ok(ico) = fs::read(&ico_path) {
        if ico.len() >= 6 {
            let count = u16::from_le_bytes([ico[4], 5]) as usize;
            let mut group: Vec<u8> = vec![0, 0, 1, 0];
            group.extend_from_slice(&(count as u16).to_le_bytes());
            let mut image_id = 0u32;
            for i in 0..count {
                let base = 6 + i * 16;
                if base + 16 > ico.len() {
                    break;
                }
                let e = &ico[base..base + 16];
                let bytes = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
                let offset = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
                if offset + bytes > ico.len() {
                    continue;
                }
                image_id += 1;
                resources.push((RT_ICON, image_id, ico[offset..offset + bytes].to_vec()));
                group.extend_from_slice(&e[0..4]); // width, height, colors, reserved
                group.extend_from_slice(&e[4..8]); // planes, bit count
                group.extend_from_slice(&(bytes as u32).to_le_bytes());
                group.extend_from_slice(&(image_id as u16).to_le_bytes());
            }
            resources.push((RT_GROUP_ICON, 1, group));
        }
    }

    // type -> id -> data
    let mut types: Vec<(u32, Vec<(u32, RsrcNode)>)> = Vec::new();
    for (ty, id, data) in resources {
        let lang_dir = RsrcNode::Dir(vec![(0x0409, RsrcNode::Data(data))]);
        match types.iter_mut().find(|(t, _)| *t == ty) {
            Some((_, ids)) => ids.push((id, lang_dir)),
            None => types.push((ty, vec![(id, lang_dir)])),
        }
    }
    for (_, ids) in types.iter_mut() {
        ids.sort_by_key(|(id, _)| *id);
    }
    types.sort_by_key(|(ty, _)| *ty);
    let root_node = RsrcNode::Dir(types.into_iter().map(|(ty, ids)| (ty, RsrcNode::Dir(ids))).collect());

    let mut buf: Vec<u8> = Vec::new();
    let mut relocs: Vec<(usize, usize)> = Vec::new();
    let mut blobs: Vec<Vec<u8>> = Vec::new();
    emit_dir(&mut buf, match &root_node { RsrcNode::Dir(e) => e, _ => unreachable!() }, &mut relocs, &mut blobs);

    // Append data blobs, 4-byte aligned, and remember their offsets.
    let mut blob_offsets = vec![0usize; blobs.len()];
    for (i, data) in blobs.iter().enumerate() {
        while buf.len() % 4 != 0 {
            buf.push(0);
        }
        blob_offsets[i] = buf.len();
        buf.extend_from_slice(data);
    }
    while buf.len() % 4 != 0 {
        buf.push(0);
    }

    // Data entries: addend for the REL32NB relocation that overwrites them.
    for (pos, blob_index) in &relocs {
        let addend = blob_offsets[*blob_index] as u32;
        buf[*pos..*pos + 4].copy_from_slice(&addend.to_le_bytes());
    }

    // Trailer of relocation offsets for write_coff.
    for (pos, _) in &relocs {
        buf.extend_from_slice(&(*pos as u32).to_le_bytes());
    }

    let obj = out_dir.join("miden_rsrc.obj");
    write_coff(&obj, &buf, relocs.len());
    println!("cargo:rustc-link-arg={}", obj.display());
    println!("cargo:rerun-if-changed={}", root.join("rsrc").join("build_rsrc.rs").display());
}
