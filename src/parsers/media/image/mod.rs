//! Image file metadata extraction

mod bmp;
mod constants;
mod gif;
mod jpeg;
mod png;
mod svg;
mod tiff;
mod webp;

pub mod metadata;

use anyhow::Result;
use image::ImageReader;
use metadata::{FormatMetadata, format_from_string};
use std::io::Cursor;

use crate::config::RuntimeConfig;
use crate::parsers::ParseResult;
use crate::results::ImageMetadata;

/// Extract image metadata
/// Uses `into_dimensions()` to read only header metadata without decoding the full image
///
/// # Errors
///
/// Currently always returns [`Ok`]; malformed images yield partial metadata rather than an error.
pub fn extract_image_metadata(
    content_ref: &[u8],
    stats_ref: &ParseResult,
    _config_ref: &RuntimeConfig,
) -> Result<ImageMetadata> {
    let stream_size = Some(stats_ref.byte_count);

    // SVG is classified as Image but is not supported by the `image` crate's dimension API.
    // Parse root width/height/viewBox instead of writing 0×0 placeholders (THI-163).
    if svg::looks_like_svg(content_ref) {
        let (width, height) = svg::extract_dimensions(content_ref).unwrap_or((0, 0));
        let aspect_ratio = (height > 0).then_some(width as f64 / height as f64);
        return Ok(ImageMetadata {
            width,
            height,
            aspect_ratio,
            stream_size,
            format: Some("Svg".to_string()),
            ..Default::default()
        });
    }

    let reader = ImageReader::new(Cursor::new(content_ref));

    match reader.with_guessed_format() {
        Ok(reader) => {
            let format = reader.format().map(|f| format!("{f:?}"));

            // Extract format-specific metadata based on detected format
            // This can be done even if into_dimensions() fails, since header-only parsing
            // doesn't require full image decoding
            let (chroma_subsampling, compression, bit_depth, color_type) = format
                .as_deref()
                .and_then(format_from_string)
                .map_or((None, None, None, None), |image_format| {
                    (
                        image_format.extract_chroma_subsampling(content_ref),
                        image_format.extract_compression(content_ref),
                        image_format.extract_bit_depth(content_ref),
                        image_format.extract_color_type(content_ref),
                    )
                });

            // Use into_dimensions() instead of decode() - reads only header metadata
            // This is much faster as it doesn't decompress/decode the entire image
            match reader.into_dimensions() {
                Ok((width, height)) => {
                    let width_usize = width as usize;
                    let height_usize = height as usize;
                    // Calculate aspect ratio
                    let aspect_ratio = if height_usize > 0 {
                        Some(width_usize as f64 / height_usize as f64)
                    } else {
                        None
                    };

                    Ok(ImageMetadata {
                        width: width_usize,
                        height: height_usize,
                        aspect_ratio,
                        stream_size,
                        color_type,
                        format,
                        chroma_subsampling,
                        compression,
                        bit_depth,
                    })
                }
                Err(_) => {
                    // Failed to read dimensions — leave width/height at 0 so Serialize omits them
                    Ok(ImageMetadata {
                        stream_size,
                        color_type,
                        format,
                        chroma_subsampling,
                        compression,
                        bit_depth,
                        ..Default::default()
                    })
                }
            }
        }
        Err(_) => {
            // Could not determine format, return empty metadata
            Ok(ImageMetadata {
                stream_size,
                ..Default::default()
            })
        }
    }
}

crate::no_template_mining!(
    extract_image_templates,
    "Images don't have templates, return empty result."
);
