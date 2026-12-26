//! Gives the Windows program its icon and says what it is, without any dependency: Microsoft's linker accepts a .res
//! file, which is a list of blocks. A program without a name or a version looks suspicious to antivirus software.
//!
//! Its manifest only asks for the current version of Windows' controls: the question of `window.rs` needs them.

const MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
</assembly>"#;

fn main() {
    println!("cargo:rerun-if-changed=src/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    let variable = |name: &str| std::env::var(name).unwrap_or_default();
    if variable("CARGO_CFG_TARGET_OS") != "windows" || variable("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    let file = std::path::Path::new(&variable("OUT_DIR")).join("icon.res");
    let mut res = resources(include_bytes!("src/icon.ico"));
    block(&mut res, 16, 1, &version_info(&variable("CARGO_PKG_VERSION")));
    block(&mut res, 24, 1, MANIFEST.as_bytes());
    std::fs::write(&file, res).expect("could not write the icon");
    println!("cargo:rustc-link-arg-bins={}", file.display());
}

/// From an .ico file to a .res: each image is a resource, and so is the list of them all.
fn resources(ico: &[u8]) -> Vec<u8> {
    const ICON: u16 = 3;
    const GROUP: u16 = 14;
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut res = Vec::new();
    block(&mut res, 0, 0, &[]);
    let mut group = ico[..6].to_vec();
    for (id, entry) in (1..=count).zip(ico[6..].chunks(16)) {
        let number = |at: usize| u32::from_le_bytes([entry[at], entry[at + 1], entry[at + 2], entry[at + 3]]) as usize;
        let (size, start) = (number(8), number(12));
        block(&mut res, ICON, id, &ico[start..start + size]);
        // In the list, the number of the resource takes the place of its position in the file.
        group.extend(&entry[..12]);
        group.extend(id.to_le_bytes());
    }
    block(&mut res, GROUP, 1, &group);
    res
}

/// What Windows shows in the file's properties: a tree of nodes, each with its name and its value.
fn version_info(version: &str) -> Vec<u8> {
    let mut parts = version.split(['.', '-']).map(|n| n.parse::<u16>().unwrap_or(0));
    let mut part = || u32::from(parts.next().unwrap_or(0));
    let (high, low) = (part() << 16 | part(), part() << 16);
    // Signature, format, file and product versions, flags, Windows, program.
    let fixed: Vec<u8> = [0xfeef_04bd, 0x1_0000, high, low, high, low, 0x3f, 0, 0x4_0004, 1, 0, 0, 0].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    let texts = [
        ("CompanyName", "AdairRempty"),
        ("FileDescription", "Cenzontle Live"),
        ("FileVersion", version),
        ("InternalName", "cenzontle-live"),
        ("LegalCopyright", "AdairRempty. Apache License 2.0 with Commons Clause"),
        ("OriginalFilename", "cenzontle-live.exe"),
        ("ProductName", "Cenzontle Live"),
        ("ProductVersion", version),
    ];
    let texts = texts.map(|(name, text)| node(name, &wide(text), true, &[]));
    // 0409: English. 04b0: the texts are in Unicode.
    let texts = node("StringFileInfo", &[], true, &[node("040904b0", &[], true, &texts)]);
    let language = node("VarFileInfo", &[], true, &[node("Translation", &[0x09, 0x04, 0xb0, 0x04], false, &[])]);
    node("VS_VERSION_INFO", &fixed, false, &[texts, language])
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn node(name: &str, value: &[u8], is_text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    // The length of a text is counted in letters.
    let size = if is_text { value.len() / 2 } else { value.len() } as u16;
    let mut n = vec![0, 0];
    n.extend(size.to_le_bytes());
    n.extend(u16::from(is_text).to_le_bytes());
    n.extend(wide(name));
    for part in std::iter::once(value).chain(children.iter().map(Vec::as_slice)).filter(|p| !p.is_empty()) {
        n.resize(n.len().next_multiple_of(4), 0);
        n.extend(part);
    }
    let length = n.len() as u16;
    n[..2].copy_from_slice(&length.to_le_bytes());
    n
}

fn block(res: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    const HEADER: u32 = 32;
    const DISCARDABLE_AND_SHARED: u16 = 0x1030;
    const ENGLISH: u16 = 0x0409;
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(HEADER.to_le_bytes());
    for number in [kind, id] {
        res.extend([0xff, 0xff]);
        res.extend(number.to_le_bytes());
    }
    res.extend(0u32.to_le_bytes());
    // The first block is empty: it marks the format.
    let (memory, language) = if kind == 0 { (0, 0) } else { (DISCARDABLE_AND_SHARED, ENGLISH) };
    res.extend(memory.to_le_bytes());
    res.extend(language.to_le_bytes());
    res.extend([0; 8]);
    res.extend(data);
    res.resize(res.len().next_multiple_of(4), 0);
}
