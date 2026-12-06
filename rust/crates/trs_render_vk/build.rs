//! Compiles `shaders/*.vert|frag|comp` (GLSL 450) to SPIR-V with naga, so no Vulkan SDK or C++ toolchain is needed
//! on any OS (PLATFORM_ARCHITECTURE.md §6.1). The words land in `OUT_DIR/<name>.spv` for `include_bytes!`.
//!
//! naga workarounds: `ADJUST_COORDINATE_SPACE` is dropped (it flips y for WGSL sources; GLSL already uses Vulkan's
//! clip space); combined image samplers do not exist in naga's GLSL frontend, so shaders use `texture2D` + `sampler`.

use std::path::Path;

use naga::back::spv;
use naga::front::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let dir = Path::new("shaders");
    println!("cargo:rerun-if-changed=shaders");
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        let stage = match path.extension().and_then(|e| e.to_str()) {
            Some("vert") => naga::ShaderStage::Vertex,
            Some("frag") => naga::ShaderStage::Fragment,
            Some("comp") => naga::ShaderStage::Compute,
            _ => continue,
        };
        println!("cargo:rerun-if-changed={}", path.display());
        let source = std::fs::read_to_string(&path).unwrap();
        let name = path.file_name().unwrap().to_str().unwrap();
        let module = glsl::Frontend::default()
            .parse(&glsl::Options::from(stage), &source)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
        let info = Validator::new(ValidationFlags::all(), Capabilities::IMMEDIATES)
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
        let mut options = spv::Options::default();
        options.flags.remove(spv::WriterFlags::ADJUST_COORDINATE_SPACE);
        let pipeline = spv::PipelineOptions { shader_stage: stage, entry_point: "main".into() };
        let words = spv::write_vec(&module, &info, &options, Some(&pipeline))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        std::fs::write(Path::new(&out).join(format!("{name}.spv")), bytes).unwrap();
    }
}
