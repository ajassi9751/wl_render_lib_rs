use crate::render::argb::Argb;
use crate::render::image::{ImageBackend, Pixels};

pub struct Png;

impl ImageBackend for Png {
    fn parse_rgb(path: &str) -> std::io::Result<(Vec<Argb>, Pixels, Pixels)> {
        let file = std::fs::File::open(path)?;
        let mut decoder = png::Decoder::new(std::io::BufReader::new(file));

        // Ensure palettes, transparency, and 16-bit images are normalized to 8-bit RGBA
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);

        let mut reader = decoder
            .read_info()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

        // Allocate exact byte buffer required by the decoder
        let mut raw_buf = vec![
            0u8;
            reader
                .output_buffer_size()
                .ok_or_else(|| std::io::Error::new(
                    std::io::ErrorKind::Other,
                    "Couldn't get output buffer size"
                ))?
        ];
        let info = reader.next_frame(&mut raw_buf)?;

        // Truncate to the actual frame size returned in info
        let valid_bytes = &raw_buf[..info.buffer_size()];

        // Convert raw bytes into your Argb struct collection safely
        let data: Vec<Argb> = valid_bytes
            .chunks_exact(4)
            .map(|chunk| {
                // Adjust indices (chunk[0], [1], [2], [3]) depending on
                // whether your Argb expects RGBA or BGRA byte order.
                Argb::new(chunk[3], chunk[0], chunk[1], chunk[2])
            })
            .collect();

        Ok((data, info.width, info.height))
    }
}

#[test]
fn png_img_test() {
    let mut rgb: Vec<Argb> = Png::parse_rgb("qoi_test_images/qoi_logo.png").unwrap().0; // Relies on the filesystem, bad test, I know
    rgb.shrink_to_fit(); // Vec doesn't need to grow anymore
                         // println!("{:?}", rgb);
}
