//! A mod writes one function in GLSL 450, `vec4 shade(vec2 at)`: the color of a pixel. What it can use is in `HEAD`.
//!
//! ```text
//! Shaders/NAME.screen.glsl     over the finished picture of the world, before the interface: `scene(at)` is that picture
//! Shaders/NAME.sky.glsl        in front of the sky and behind everything else: the color with how much of it (alpha), not multiplied
//!   at          0 to 1 over the window, from the upper left corner
//!   size        the window in pixels        camera     the upper left corner of the window in the world, in pixels
//!   time        seconds                     strength   what the code says, 0 to 1
//!   own         three numbers of the code
//! ```

use naga::back::spv;
use naga::front::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

/// `trs_render_vk`'s fragment layouts. Registers: 0 size and camera, 1 time and strength, 2 own.
const SCREEN: &str = "#version 450
layout(set = 0, binding = 0) uniform texture2D scene_image;
layout(set = 0, binding = 4) uniform sampler scene_sampler;
layout(set = 0, binding = 6) uniform ScreenBlock { vec4 c[16]; vec4 tint; } block;
layout(location = 0) in vec2 v_uv;
layout(location = 0) out vec4 out_color;
#define size (block.c[0].xy)
#define camera (block.c[0].zw)
#define time (block.c[1].x)
#define strength (block.c[1].y)
#define own (block.c[2].xyz)
vec4 scene(vec2 p) { return textureLod(sampler2D(scene_image, scene_sampler), p, 0.0); }
";
const SCREEN_END: &str = "
void main() { out_color = shade(v_uv); }
";
const SKY: &str = "#version 450
layout(std430, set = 1, binding = 0) readonly buffer MiscBlocks { vec4 blocks[]; };
layout(push_constant) uniform Push { vec2 viewport; uint block; uint spare; } push;
layout(location = 0) in vec4 v_color;
layout(location = 1) in vec3 v_t0;
layout(location = 2) in vec2 v_t1;
layout(location = 0) out vec4 out_color;
#define size (blocks[int(push.block) * 24].xy)
#define camera (blocks[int(push.block) * 24].zw)
#define time (blocks[int(push.block) * 24 + 1].x)
#define strength (blocks[int(push.block) * 24 + 1].y)
#define own (blocks[int(push.block) * 24 + 2].xyz)
";
const SKY_END: &str = "
void main() { vec4 c = shade(v_t0.xy); out_color = vec4(c.rgb * c.a, c.a); }
";

/// The words of the fragment stage, or what is wrong, with the line of the mod's file.
pub fn compile(source: &str, sky: bool) -> Result<Vec<u8>, String> {
    let (head, end) = if sky { (SKY, SKY_END) } else { (SCREEN, SCREEN_END) };
    let whole = format!("{head}{source}{end}");
    let first = head.lines().count() as u32;
    let at = |span: Option<naga::Span>| span.map_or(String::new(), |s| format!("line {}: ", s.location(&whole).line_number.saturating_sub(first).max(1)));
    let stage = naga::ShaderStage::Fragment;
    let module = glsl::Frontend::default().parse(&glsl::Options::from(stage), &whole).map_err(|e| e.errors.first().map_or("it cannot be read".into(), |e| format!("{}{}", at(Some(e.meta)), e.kind)))?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::IMMEDIATES).validate(&module).map_err(|e| {
        let why = std::error::Error::source(e.as_inner()).map_or(String::new(), |s| format!(" ({s})"));
        format!("{}{}{why}", at(e.spans().next().map(|s| s.0)), e.as_inner())
    })?;
    let mut options = spv::Options::default();
    options.flags.remove(spv::WriterFlags::ADJUST_COORDINATE_SPACE);
    let words = spv::write_vec(&module, &info, &options, Some(&spv::PipelineOptions { shader_stage: stage, entry_point: "main".into() })).map_err(|e| e.to_string())?;
    Ok(words.iter().flat_map(|w| w.to_le_bytes()).collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_kinds_compile_and_a_mistake_has_its_line() {
        let ok = "vec4 shade(vec2 at) {\n    float w = sin(at.y * 20.0 + time) * own.x;\n    return SOURCE * strength;\n}";
        assert_eq!(super::compile(&ok.replace("SOURCE", "scene(at + vec2(w, 0.0))"), false).map(|w| w[..4].to_vec()), Ok(vec![3, 2, 0x23, 7]));
        assert_eq!(super::compile(&ok.replace("SOURCE", "vec4(camera / size, w, 1.0)"), true).map(|w| w.is_empty()), Ok(false));
        let e = super::compile("vec4 shade(vec2 at) {\n    return nothing;\n}", false).unwrap_err();
        assert!(e.starts_with("line 2: "), "{e}");
    }
}
