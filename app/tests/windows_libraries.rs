//! On Windows the program's libraries come from System32 alone, never from the folder it was started in, which is
//! often Downloads. The build asks the linker for it (`build.rs`), the C runtime is linked in (`.cargo/config.toml`),
//! and this test reads both off a program the build made: its own.

use std::path::Path;

#[cfg(test)]
fn text(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("a file of the project")
}

#[test]
fn the_build_keeps_windows_libraries_to_the_system() {
    let build = text("build.rs");
    assert!(build.contains("cargo:rustc-link-arg=/DEPENDENTLOADFLAG:0x800"), "build.rs no longer asks for System32");
    assert!(build.contains("windows_libraries_from_the_system();"), "build.rs no longer calls it");
    let config = text("../.cargo/config.toml");
    let windows = config.split("[target.x86_64-pc-windows-msvc]").nth(1).and_then(|rest| rest.lines().nth(1));
    let flags = windows.expect("the Windows target's flags");
    for flag in ["target-feature=+crt-static", "control-flow-guard"] {
        assert!(flags.contains(flag), "{flag} is gone from {flags}");
    }
    let protection = text("src/protection.rs");
    assert!(protection.contains("SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH::SYSTEM32)"));
}

/// Reads the program's header as Windows does: the load configuration's `DependentLoadFlags`, and the libraries it
/// names, among which no C runtime may be.
#[cfg(test)]
#[cfg(all(windows, target_env = "msvc"))]
mod program {
    const SYSTEM32: u16 = 0x800;
    const GUARD_CF: u16 = 0x4000;

    fn u16_at(data: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(data.get(at..at + 2).and_then(|b| b.try_into().ok()).expect("two bytes"))
    }

    fn u32_at(data: &[u8], at: usize) -> usize {
        let value = u32::from_le_bytes(data.get(at..at + 4).and_then(|b| b.try_into().ok()).expect("four bytes"));
        usize::try_from(value).expect("an offset")
    }

    struct Image {
        data: Vec<u8>,
        optional: usize,
        sections: Vec<(usize, usize, usize)>,
    }

    impl Image {
        fn own() -> Self {
            let data = std::fs::read(std::env::current_exe().expect("this program")).expect("its bytes");
            let header = u32_at(&data, 0x3c);
            assert_eq!(data.get(header..header + 4), Some(&b"PE\0\0"[..]));
            let count = usize::from(u16_at(&data, header + 6));
            let optional_size = usize::from(u16_at(&data, header + 20));
            let optional = header + 24;
            assert_eq!(u16_at(&data, optional), 0x20b, "a 64-bit image");
            let table = optional + optional_size;
            let sections = (0..count)
                .map(|index| {
                    let at = table + index * 40;
                    (u32_at(&data, at + 12), u32_at(&data, at + 8).max(u32_at(&data, at + 16)), u32_at(&data, at + 20))
                })
                .collect();
            Self { data, optional, sections }
        }

        fn offset(&self, rva: usize) -> usize {
            let (start, _, raw) = self
                .sections
                .iter()
                .find(|(start, size, _)| (*start..start + size).contains(&rva))
                .expect("an address within a section");
            rva - start + raw
        }

        /// The data directory's entry: where it lies, and how long it is.
        fn directory(&self, index: usize) -> (usize, usize) {
            let at = self.optional + 112 + index * 8;
            (u32_at(&self.data, at), u32_at(&self.data, at + 4))
        }

        fn libraries(&self) -> Vec<String> {
            let (imports, _) = self.directory(1);
            let mut names = Vec::new();
            let mut at = self.offset(imports);
            while u32_at(&self.data, at + 12) != 0 {
                let name = self.offset(u32_at(&self.data, at + 12));
                let end = self.data.get(name..).and_then(|rest| rest.iter().position(|b| *b == 0)).expect("an end");
                names.push(String::from_utf8_lossy(self.data.get(name..name + end).expect("a name")).to_lowercase());
                at += 20;
            }
            names
        }
    }

    #[test]
    fn the_loader_is_sent_to_system32_for_every_library_named() {
        let image = Image::own();
        let (config, size) = image.directory(10);
        assert!(size > 80, "no load configuration");
        let flags = u16_at(&image.data, image.offset(config) + 78);
        assert_eq!(flags & SYSTEM32, SYSTEM32, "DependentLoadFlags is {flags:#x}");
    }

    #[test]
    fn control_flow_guard_is_on() {
        let image = Image::own();
        let characteristics = u16_at(&image.data, image.optional + 70);
        assert_eq!(characteristics & GUARD_CF, GUARD_CF, "DllCharacteristics is {characteristics:#x}");
    }

    #[test]
    fn no_c_runtime_is_looked_for_beside_the_program() {
        let libraries = Image::own().libraries();
        assert!(libraries.iter().any(|name| name == "kernel32.dll"), "{libraries:?}");
        for name in &libraries {
            assert!(!name.starts_with("vcruntime") && !name.starts_with("api-ms-win-crt"), "{name} in {libraries:?}");
        }
    }
}
