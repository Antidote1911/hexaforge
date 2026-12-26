use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    C,
    Cpp,
    Java,
    Python,
    CSharp,
    JavaScript,
    Rust,
    Lua,
    Go,
    Crystal,
    Swift,
    Pascal,
}

use Language::*;
impl Language {
    pub const ALL: [Self; 12] = [
        C, Cpp, Java, Python, CSharp, JavaScript, Rust, Lua, Go, Crystal, Swift, Pascal,
    ];
    pub fn label(self) -> &'static str {
        match self {
            C => "C",
            Cpp => "C++",
            Java => "Java",
            Python => "Python",
            CSharp => "C#",
            JavaScript => "JavaScript",
            Rust => "Rust",
            Lua => "Lua",
            Go => "Go",
            Crystal => "Crystal",
            Swift => "Swift",
            Pascal => "Pascal",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            C => "c",
            Cpp => "cpp",
            Java => "java",
            Python => "py",
            CSharp => "cs",
            JavaScript => "js",
            Rust => "rs",
            Lua => "lua",
            Go => "go",
            Crystal => "cr",
            Swift => "swift",
            Pascal => "pas",
        }
    }
    pub fn wrapper(self, n: u64) -> (String, &'static str) {
        match self {
            C => ("const unsigned char data[] = {".into(), "};"),
            Cpp => ("constexpr unsigned char data[] = {".into(), "};"),
            Java => ("byte[] data = {".into(), "};"),
            Python => ("data = bytes([".into(), "])"),
            CSharp => ("byte[] data = new byte[] {".into(), "};"),
            JavaScript => ("const data = new Uint8Array([".into(), "]);"),
            Rust => ("const DATA: &[u8] = &[".into(), "];"),
            Lua => ("local data = {".into(), "}"),
            Go => ("var data = []byte{".into(), "}"),
            Crystal => ("data = [".into(), "] of UInt8"),
            Swift => ("let data: [UInt8] = [".into(), "]"),
            Pascal => (
                format!("const Data: array[0..{}] of Byte = (", n.saturating_sub(1)),
                ");",
            ),
        }
    }
    pub fn prefix(self) -> &'static str {
        match self {
            Pascal => "$",
            Java => "(byte)0x",
            _ => "0x",
        }
    }
    pub fn suffix(self) -> &'static str {
        if self == Crystal { "_u8" } else { "" }
    }
}
