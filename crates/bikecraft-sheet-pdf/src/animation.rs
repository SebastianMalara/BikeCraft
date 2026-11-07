use super::raster::{render_pixmap, Size};
use gif::{DisposalMethod, Encoder, Frame, Repeat};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    width_px: u32,
    delay_ms: u16,
    repeat: bool,
    boomerang: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            width_px: 800,
            delay_ms: 120,
            repeat: true,
            boomerang: false,
        }
    }
}

pub struct Animation {
    pub bytes: Vec<u8>,
    pub width: u16,
    pub height: u16,
    pub frame_count: usize,
}

pub fn encode(frames: &[String], options: Options) -> Result<Animation, String> {
    if !(2..=48).contains(&frames.len())
        || frames.iter().map(String::len).sum::<usize>() > super::MAX_EXPORT_INPUT_BYTES
    {
        return Err("Il GIF richiede da 2 a 48 disegni entro 24 MB complessivi.".into());
    }
    if !(160..=1200).contains(&options.width_px) {
        return Err("Scegli una larghezza da 160 a 1.200 pixel.".into());
    }
    if !(20..=5000).contains(&options.delay_ms) || !options.delay_ms.is_multiple_of(10) {
        return Err("Scegli da 20 a 5.000 ms, a passi di 10 ms.".into());
    }
    let mut order: Vec<_> = (0..frames.len()).collect();
    if options.boomerang {
        let start = usize::from(options.repeat);
        order.extend((start..frames.len() - 1).rev());
    }
    let svg_options = super::svg_options();
    let size = Size::Width {
        width_px: options.width_px,
    };
    let render = |index: usize| {
        render_pixmap(&frames[index], size, &svg_options)
            .map(|(pixmap, _)| pixmap)
            .map_err(|error| format!("Fotogramma {}. {error}", index + 1))
    };
    let first = render(0)?;
    let (width, height) = (first.width() as u16, first.height() as u16);
    if height > 1200 || order.len() as u64 * u64::from(width) * u64::from(height) > 60_000_000 {
        return Err("Riduci larghezza o numero di fotogrammi del GIF.".into());
    }
    let error = |_| "Non è stato possibile codificare il GIF.".to_string();
    let mut gif = Encoder::new(Vec::new(), width, height, &[]).map_err(error)?;
    if options.repeat {
        gif.set_repeat(Repeat::Infinite).map_err(error)?;
    }
    let mut first = Some(first);
    for &index in &order {
        let mut pixels = match first.take() {
            Some(pixmap) => pixmap,
            None => render(index)?,
        };
        if (pixels.width(), pixels.height()) != (u32::from(width), u32::from(height)) {
            return Err(format!("Fotogramma {}. Dimensioni incoerenti.", index + 1));
        }
        let mut frame = Frame::from_rgba_speed(width, height, pixels.data_mut(), 10);
        frame.delay = options.delay_ms / 10;
        frame.dispose = DisposalMethod::Keep;
        gif.write_frame(&frame).map_err(error)?;
    }
    Ok(Animation {
        bytes: gif.into_inner().map_err(error)?,
        width,
        height,
        frame_count: order.len(),
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn encode_gif(
    frames_json: &str,
    settings_json: &str,
) -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    let frames: Vec<String> = serde_json::from_str(frames_json)
        .map_err(|_| wasm_bindgen::JsValue::from_str("Fotogrammi GIF non validi."))?;
    let options = serde_json::from_str(settings_json)
        .map_err(|_| wasm_bindgen::JsValue::from_str("Impostazioni GIF non valide."))?;
    encode(&frames, options)
        .map(|gif| gif.bytes)
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error))
}
