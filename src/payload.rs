//! Embedded Fight Night Round 3 runtime payload. Work: djultra64.

pub struct PayloadFile {
    pub name: &'static str,
    pub data: &'static [u8],
    pub executable: bool,
}

pub static PAYLOAD: &[PayloadFile] = &[
    PayloadFile {
        name: "fnr3",
        data: include_bytes!(concat!(env!("FNR3_PAYLOAD_DIR"), "/fnr3")),
        executable: true,
    },
    PayloadFile {
        name: "librexruntime.so",
        data: include_bytes!(concat!(env!("FNR3_PAYLOAD_DIR"), "/librexruntime.so")),
        executable: false,
    },
    PayloadFile {
        name: "librexgpu-xenos.so",
        data: include_bytes!(concat!(env!("FNR3_PAYLOAD_DIR"), "/librexgpu-xenos.so")),
        executable: false,
    },
    PayloadFile {
        name: "extract-xiso",
        data: include_bytes!(concat!(
            env!("FNR3_PAYLOAD_DIR"),
            "/support/extract-xiso"
        )),
        executable: true,
    },
    PayloadFile {
        name: "frontend_overrides.py",
        data: include_bytes!(concat!(
            env!("FNR3_PAYLOAD_DIR"),
            "/tools/frontend_overrides.py"
        )),
        executable: false,
    },
    PayloadFile {
        name: "build_glyph_overrides.py",
        data: include_bytes!(concat!(
            env!("FNR3_PAYLOAD_DIR"),
            "/tools/port-input/build_glyph_overrides.py"
        )),
        executable: false,
    },
    PayloadFile {
        name: "original-glyph-hashes.json",
        data: include_bytes!(concat!(
            env!("FNR3_PAYLOAD_DIR"),
            "/tools/port-input/original-glyph-hashes.json"
        )),
        executable: false,
    },
];

pub const MANIFEST_JSON: &str = include_str!(concat!(
    env!("FNR3_PAYLOAD_DIR"),
    "/support/input-manifest.json"
));

pub const AUTOHIDE_CURSOR_PY: &str = include_str!(concat!(
    env!("FNR3_PAYLOAD_DIR"),
    "/fnr3-autohide-cursor.py"
));

pub const PAYLOAD_VERSION: &str = "fnr3-rust-launcher-1";
