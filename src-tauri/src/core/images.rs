//! Converts one image file at a time.

use std::{
    fs::File,
    io::{self, BufWriter, Write},
    panic::catch_unwind,
    path::{Path, PathBuf},
};

use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageReader, Rgba,
    codecs::{
        bmp::BmpEncoder, gif::GifEncoder, jpeg::JpegEncoder, png::PngEncoder, tiff::TiffEncoder,
        webp::WebPEncoder,
    },
    metadata::Orientation,
};
use serde::Deserialize;
use tempfile::NamedTempFile;

/// For one picture in memory: roughly 130 megapixels with transparency.
const MAX_BYTES: u64 = 512 * 1024 * 1024;
const MAX_COPIES: u32 = 10_000;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Png,
    Jpg,
    Webp,
    Gif,
    Bmp,
    Tiff,
}

impl Format {
    fn ending(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Webp => "webp",
            Self::Gif => "gif",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
        }
    }
}

/// Saves a converted copy in `folder`, under the same name with the new ending.
/// Never replaces a file: a name that is taken gets a number. `quality` is from 1
/// to 100, and only JPEG has it.
pub fn convert(
    source: &Path,
    folder: &Path,
    format: Format,
    quality: u8,
) -> Result<PathBuf, String> {
    // The file is not trusted, and a mistake in a decoder must not end the addon's thread.
    let (image, profile) =
        catch_unwind(|| read(source)).unwrap_or_else(|_| Err("this image is damaged".into()))?;
    let name = source.file_stem().unwrap_or_default().to_string_lossy();
    let file = temporary(folder).map_err(|e| format!("could not save in the folder: {e}"))?;
    let mut output = BufWriter::new(file);
    write(image, profile, &mut output, format, quality)
        .map_err(|e| format!("could not convert it: {e}"))?;
    let file = output
        .into_inner()
        .map_err(|e| format!("could not save it: {e}"))?;
    keep(file, folder, &name, format.ending()).map_err(|e| format!("could not save it: {e}"))
}

/// The first picture in the file, the right way up, and its colour profile.
fn read(source: &Path) -> Result<(DynamicImage, Option<Vec<u8>>), String> {
    const UNREADABLE: &str = "damaged, or not a supported image";
    // Goes by the contents, because the ending can be wrong.
    let mut decoder = ImageReader::open(source)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|e| format!("could not open it: {e}"))?
        .into_decoder()
        .map_err(|_| UNREADABLE)?;
    if decoder.total_bytes() > MAX_BYTES {
        return Err("this image is too large".into());
    }
    let profile = decoder.icc_profile().ok().flatten();
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| UNREADABLE)?;
    image.apply_orientation(orientation);
    Ok((image, profile))
}

fn write(
    image: DynamicImage,
    profile: Option<Vec<u8>>,
    output: &mut impl WriteSeek,
    format: Format,
    quality: u8,
) -> image::ImageResult<()> {
    let image = fit(image, format);
    let profile = profile.filter(|profile| describes(profile, &image));
    match format {
        Format::Png => encode(&image, profile, PngEncoder::new(output)),
        Format::Jpg => {
            let encoder = JpegEncoder::new_with_quality(output, quality.clamp(1, 100));
            encode(&image, profile, encoder)
        }
        Format::Webp => encode(&image, profile, WebPEncoder::new_lossless(output)),
        Format::Tiff => encode(&image, profile, TiffEncoder::new(output)),
        Format::Bmp => encode(&image, profile, BmpEncoder::new(output)),
        Format::Gif => {
            let (width, height) = (image.width(), image.height());
            GifEncoder::new(output).encode(
                image.as_bytes(),
                width,
                height,
                ExtendedColorType::Rgba8,
            )
        }
    }
}

trait WriteSeek: Write + io::Seek {}
impl<T: Write + io::Seek> WriteSeek for T {}

fn encode(
    image: &DynamicImage,
    profile: Option<Vec<u8>>,
    mut encoder: impl ImageEncoder,
) -> image::ImageResult<()> {
    if let Some(profile) = profile {
        // Not every format can hold one.
        let _ = encoder.set_icc_profile(profile);
    }
    image.write_with_encoder(encoder)
}

/// Turns the image into the kind of pixels that the format can hold.
fn fit(image: DynamicImage, format: Format) -> DynamicImage {
    let grey = !image.color().has_color();
    match format {
        Format::Jpg | Format::Bmp => {
            let image = if image.color().has_alpha() {
                on_white(&image)
            } else {
                image
            };
            if grey {
                image.into_luma8().into()
            } else {
                image.into_rgb8().into()
            }
        }
        Format::Webp if !image.color().has_alpha() => image.into_rgb8().into(),
        Format::Webp | Format::Gif => image.into_rgba8().into(),
        // These hold up to 16 bits, but PNG has no fractions.
        Format::Png | Format::Tiff => match image {
            DynamicImage::ImageRgb32F(_) => image.into_rgb16().into(),
            DynamicImage::ImageRgba32F(_) => image.into_rgba16().into(),
            // TIFF has no grey with transparency here.
            DynamicImage::ImageLumaA8(_) if format == Format::Tiff => image.into_rgba8().into(),
            DynamicImage::ImageLumaA16(_) if format == Format::Tiff => image.into_rgba16().into(),
            other => other,
        },
    }
}

/// For formats without transparency, which would otherwise show whatever is behind it.
fn on_white(image: &DynamicImage) -> DynamicImage {
    let mut pixels = image.to_rgba8();
    for Rgba([r, g, b, alpha]) in pixels.pixels_mut() {
        let a = u32::from(*alpha);
        for part in [r, g, b] {
            *part = ((u32::from(*part) * a + 255 * (255 - a) + 127) / 255) as u8;
        }
        *alpha = 255;
    }
    pixels.into()
}

/// Whether a colour profile is for this kind of pixels. One for printing colours, or
/// for grey, would spoil an image that is no longer stored that way.
fn describes(profile: &[u8], image: &DynamicImage) -> bool {
    let kind: &[u8] = if image.color().has_color() {
        b"RGB "
    } else {
        b"GRAY"
    };
    profile.get(16..20) == Some(kind)
}

/// Where the image is written first, so that a half-finished one never gets the real name.
fn temporary(folder: &Path) -> io::Result<NamedTempFile> {
    let mut builder = tempfile::Builder::new();
    // The dot keeps it out of lists of files.
    builder.prefix(".moth-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Like any new file. Temporary ones are otherwise closed to everybody else.
        builder.permissions(std::fs::Permissions::from_mode(0o666));
    }
    builder.tempfile_in(folder)
}

fn keep(mut file: NamedTempFile, folder: &Path, name: &str, ending: &str) -> io::Result<PathBuf> {
    for number in 1..=MAX_COPIES {
        let path = folder.join(if number == 1 {
            format!("{name}.{ending}")
        } else {
            format!("{name} ({number}).{ending}")
        });
        match file.persist_noclobber(&path) {
            Ok(File { .. }) => return Ok(path),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => file = error.file,
            Err(error) => return Err(error.error),
        }
    }
    Err(io::Error::other("there are too many files with this name"))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use image::{Luma, Rgb, RgbImage, RgbaImage};

    use super::*;

    const ALL: [Format; 6] = [
        Format::Png,
        Format::Jpg,
        Format::Webp,
        Format::Gif,
        Format::Bmp,
        Format::Tiff,
    ];

    /// Red on the left and blue on the right, 40 by 20.
    fn two_colours() -> RgbImage {
        RgbImage::from_fn(40, 20, |x, _| {
            Rgb(if x < 20 { [255, 0, 0] } else { [0, 0, 255] })
        })
    }

    fn near(pixel: Rgba<u8>, expected: [u8; 3]) -> bool {
        (0..3).all(|i| pixel.0[i].abs_diff(expected[i]) < 12)
    }

    #[test]
    fn every_format_converts_to_every_other() {
        let temp = tempfile::tempdir().unwrap();
        let first = temp.path().join("a.png");
        two_colours().save(&first).unwrap();
        for from in ALL {
            let between = convert(&first, temp.path(), from, 90).unwrap();
            for to in ALL {
                let done = convert(&between, temp.path(), to, 90).unwrap();
                let (image, _) = read(&done).unwrap();
                let pixels = image.to_rgba8();
                assert_eq!(pixels.dimensions(), (40, 20), "{from:?} to {to:?}");
                assert!(
                    near(*pixels.get_pixel(5, 10), [255, 0, 0]),
                    "{from:?} to {to:?}"
                );
                assert!(
                    near(*pixels.get_pixel(35, 10), [0, 0, 255]),
                    "{from:?} to {to:?}"
                );
                let format = image::guess_format(&fs::read(&done).unwrap()).unwrap();
                assert!(format.extensions_str().contains(&to.ending()));
            }
        }
    }

    #[test]
    fn every_kind_of_pixel_fits_every_format() {
        let temp = tempfile::tempdir().unwrap();
        let rgba = DynamicImage::from(RgbaImage::from_pixel(4, 4, Rgba([9, 9, 9, 128])));
        let kinds: [DynamicImage; 10] = [
            rgba.to_luma8().into(),
            rgba.to_luma_alpha8().into(),
            rgba.to_rgb8().into(),
            rgba.clone(),
            rgba.to_luma16().into(),
            rgba.to_luma_alpha16().into(),
            rgba.to_rgb16().into(),
            rgba.to_rgba16().into(),
            rgba.to_rgb32f().into(),
            rgba.to_rgba32f().into(),
        ];
        for image in kinds {
            for format in ALL {
                let mut output = File::create(temp.path().join("x")).unwrap();
                let color = image.color();
                write(image.clone(), None, &mut output, format, 80)
                    .unwrap_or_else(|e| panic!("{color:?} to {format:?}: {e}"));
            }
        }
    }

    #[test]
    fn never_replaces_a_file_and_leaves_nothing_behind() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("a.b.png");
        two_colours().save(&source).unwrap();
        let before = fs::read(&source).unwrap();
        let save = || convert(&source, temp.path(), Format::Png, 90).unwrap();
        assert_eq!(save(), temp.path().join("a.b (2).png"));
        assert_eq!(save(), temp.path().join("a.b (3).png"));
        assert_eq!(fs::read(&source).unwrap(), before);

        let broken = temp.path().join("broken.png");
        fs::write(&broken, &before[..before.len() / 2]).unwrap();
        fs::write(temp.path().join("text.jpg"), "not an image").unwrap();
        for name in ["broken.png", "text.jpg", "missing.png"] {
            assert!(convert(&temp.path().join(name), temp.path(), Format::Jpg, 90).is_err());
        }
        // 3 images, 2 broken ones.
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 5);
    }

    #[test]
    fn transparency_becomes_white_only_where_it_must() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("a.png");
        RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 0]))
            .save(&source)
            .unwrap();
        for format in ALL {
            let done = convert(&source, temp.path(), format, 90).unwrap();
            let pixel = read(&done).unwrap().0.to_rgba8().get_pixel(4, 4).0;
            if matches!(format, Format::Jpg | Format::Bmp) {
                assert_eq!(pixel, [255; 4], "{format:?}");
            } else {
                assert_eq!(pixel[3], 0, "{format:?}");
            }
        }
    }

    #[test]
    fn photos_stay_upright_and_keep_their_colour_profile() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("photo.jpg");
        let mut rgb_profile = vec![0; 128];
        rgb_profile[16..20].copy_from_slice(b"RGB ");
        let mut jpeg = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut jpeg, 95);
        encoder.set_icc_profile(rgb_profile.clone()).unwrap();
        DynamicImage::from(two_colours())
            .write_with_encoder(encoder)
            .unwrap();
        // Orientation 6, as from a phone held upright: turn it a quarter to the right.
        let exif = b"\xff\xe1\x00\x22Exif\0\0MM\x00\x2a\0\0\0\x08\x00\x01\x01\x12\x00\x03\0\0\0\x01\x00\x06\0\0\0\0\0\0";
        jpeg.splice(2..2, exif.iter().copied());
        fs::write(&source, jpeg).unwrap();

        let done = convert(&source, temp.path(), Format::Png, 90).unwrap();
        let (image, profile) = read(&done).unwrap();
        let pixels = image.to_rgba8();
        assert_eq!(pixels.dimensions(), (20, 40));
        assert!(near(*pixels.get_pixel(10, 5), [255, 0, 0]));
        assert!(near(*pixels.get_pixel(10, 35), [0, 0, 255]));
        assert_eq!(profile, Some(rgb_profile.clone()));
        // It would be wrong for an image that is now grey.
        let grey = image::GrayImage::from_pixel(1, 1, Luma([1])).into();
        assert!(!describes(&rgb_profile, &grey));
    }

    #[test]
    fn huge_images_are_refused_before_they_are_read() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("a.bmp");
        RgbImage::new(1, 1).save(&source).unwrap();
        let mut bytes = fs::read(&source).unwrap();
        bytes[18..22].copy_from_slice(&30_000_i32.to_le_bytes());
        bytes[22..26].copy_from_slice(&30_000_i32.to_le_bytes());
        fs::write(&source, bytes).unwrap();
        let error = convert(&source, temp.path(), Format::Png, 90).unwrap_err();
        assert!(error.contains("too large"), "{error}");
    }
}
