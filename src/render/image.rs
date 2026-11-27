use crate::util::not_null::NotNull;
use crate::util::units::angle::Angle;

use super::argb::Argb;

use std::convert::TryInto;

#[allow(unused)]
pub type Pixels = u32; // Maybe make this usize

pub struct Invalid;
pub struct Valid;

// Represents an image as an array of pixels (rgbas)
// Can be mutated with ImageRequests
#[derive(Debug)]
pub struct Image<T> {
    data: Vec<Argb>, // Think of this Vec as a coordinate plane only in the first quadrant, the image is encoded from top left to bottom right but coordinates are accesed as if in a regular first quadrant coordinate plane
    ptr: NotNull<u32>, // Pointer that will be written to, maybe should be a slice to be more explicit about size?
    width: Pixels,
    height: Pixels,
    state_marker: std::marker::PhantomData<T>,
}

#[allow(unused)]
impl Image<Invalid> {
    pub fn new(ptr: NotNull<u32>) -> Self {
        Self {
            data: Vec::new(),
            ptr: ptr,
            width: 0, // Because of needing the 0 here, maybe having different valid and invalid image structs would be better
            height: 0,
            state_marker: std::marker::PhantomData::<Invalid>,
        }
    }
    pub fn decode_image<T: ImageBackend>(self, path: &str) -> std::io::Result<Image<Valid>> {
        let (data, width, height) = T::parse_rgb(path)?;
        Ok(Image::<Valid> {
            data: data,
            ptr: self.ptr,
            width: width,
            height: height,
            state_marker: std::marker::PhantomData::<Valid>,
        })
    }
    // Forces a valid image so it is for testing only
    #[cfg(test)]
    pub fn make_valid(self) -> Image<Valid> {
        Image::<Valid> {
            data: self.data,
            ptr: self.ptr,
            width: self.width,
            height: self.height,
            state_marker: std::marker::PhantomData::<Valid>,
        }
    }
}

#[allow(unused)]
impl Image<Valid> {
    // Might make this a standalone function and remove ptr from Image
    pub fn write_to_buffer(&mut self) {
        // This copy is faster and uses SIMD
        unsafe {
            std::ptr::copy_nonoverlapping(
                self.data.as_ptr() as *const u32,
                self.ptr.get_mut(),
                (self.width * self.height)
                    .try_into()
                    .expect("Memcopy failed due to size value not fitting into usize"),
            );
        }
    }
    pub fn apply_action(&mut self, action: impl ImageActionMut) {
        action.apply(&mut self.data, self.height, self.width)
    }
    pub fn get_action_data(&mut self, action: impl ImageAction) -> Image<Valid> {
        Image::<Valid> {
            data: action.get_data(&self.data, self.height, self.width),
            ptr: self.ptr.clone(),
            width: self.width,
            height: self.height,
            state_marker: std::marker::PhantomData::<Valid>,
        }
    }
    #[inline]
    pub fn get_height(&self) -> Pixels {
        self.height
    }
    #[inline]
    pub fn get_width(&self) -> Pixels {
        self.width
    }
    fn get_coordinate_mut(&mut self, x: usize, y: usize) -> &mut Argb {
        let len = self.data.len();
        &mut self.data[(len - (y * self.width as usize)) + x]
    }
    fn get_coordinate(&self, x: usize, y: usize) -> &Argb {
        let len = self.data.len();
        &self.data[(len - (y * self.width as usize)) + x]
    }
    pub fn change_ptr(&mut self, ptr: NotNull<u32>) {
        self.ptr = ptr;
    }
    pub fn into_buffer(mut self) -> ImageBuffer {
        let mut data: Vec<Argb> = self
            .data
            .into_iter()
            .map(|mut i| {
                i.precalculate_alpha_mut();
                i
            })
            .collect();
        data.shrink_to_fit(); // Maybe not needed and might hurt performance
        ImageBuffer {
            data: data,
            ptr: self.ptr,
            size: self.width * self.height,
        }
    }
    // Data shouldn't be mutated so this is for testing
    #[cfg(test)]
    pub fn get_data_mut(&mut self) -> &mut Vec<Argb> {
        &mut self.data
    }
    // Dimensions shouldn't be altered from outside so this is only for tests
    #[cfg(test)]
    pub fn set_dimensions(&mut self, width: Pixels, height: Pixels) {
        self.width = width;
        self.height = height;
    }
}

// A struct that stores and image in an immutable state with precalculated alpha
// It is used to store an image in memory and is destroyed upon writing
// Useful for prerendering buffers before submiting it to the compositor
// This model does have some issues with data races when writing to pointers
pub struct ImageBuffer {
    data: Vec<Argb>,
    ptr: NotNull<u32>,
    size: Pixels,
}

impl ImageBuffer {
    pub fn change_ptr(&mut self, ptr: NotNull<u32>) {
        self.ptr = ptr;
    }
    pub fn write_to_buffer(&mut self) {
        // This copy is faster and uses SIMD
        unsafe {
            std::ptr::copy_nonoverlapping(
                self.data.as_ptr() as *const u32,
                self.ptr.get_mut(),
                self.size
                    .try_into()
                    .expect("Memcopy failed due to size value not fitting into usize"),
            );
        }
    }
}

pub trait ImageBackend {
    fn parse_rgb(path: &str) -> std::io::Result<(Vec<Argb>, Pixels, Pixels)>; // I would rather not use &str to represent a path but std::path::Path doesn't work well
}

#[test]
fn buffer_write_test() {
    let mut buffer: [u32; 20 * 2] = [0_u32; 20 * 2];
    let ptr = NotNull::try_from(buffer.as_mut_ptr()).unwrap();
    let mut image = Image::new(ptr).make_valid();
    image.set_dimensions(20, 2);
    image.get_data_mut().resize(40, Argb::new(1, 2, 3, 4));
    image.write_to_buffer();
    println!("{:?}", buffer);
}

// #[allow(unused)]
// pub type PixelCoordinate = (Pixels, Pixels); // Tuple of pixels, X and Y respectively

// Enum that represents an action that can be done to an image
// #[non_exhaustive] // More can be added in the future
// #[derive(Debug, PartialEq, Clone)]
// pub enum ImageActionEnum {
//     Rotate(RotationAction),
//     Translate(PixelCoordinate),
//     Transparency(i32), // Will just add or subtract transparency
//     Resize(u32),
// }

pub trait ImageActionMut {
    fn apply(&self, data: &mut Vec<Argb>, height: Pixels, width: Pixels);
}

pub trait ImageAction {
    fn get_data(&self, data: &Vec<Argb>, height: Pixels, width: Pixels) -> Vec<Argb>;
}

// Module for user facing public actions
// I should make the imports better
pub mod actions {
    use super::{Angle, Argb, ImageAction, ImageActionMut, Pixels};

    #[derive(Debug, PartialEq, Clone)]
    pub struct RotationAction {
        angle: Angle,
    }
    impl RotationAction {
        pub fn new(angle: Angle) -> Self {
            Self { angle: angle }
        }
    }
    impl ImageActionMut for RotationAction {
        fn apply(&self, data: &mut Vec<Argb>, height: Pixels, width: Pixels) {
            let src_data = data.clone();

            let cx = width as f32 / 2.0;
            let cy = height as f32 / 2.0;

            let theta = self.angle.as_radians() as f32;
            let cos_theta = theta.cos();
            let sin_theta = theta.sin();

            for iy in 0..height {
                let dy = iy as f32 - cy;
                for ix in 0..width {
                    let dx = ix as f32 - cx;

                    let sx = dx * cos_theta + dy * sin_theta + cx;
                    let sy = -dx * sin_theta + dy * cos_theta + cy;

                    let target_idx = (iy * width + ix) as usize;

                    let src_x = sx.round() as isize;
                    let src_y = sy.round() as isize;

                    if src_x >= 0 && src_x < width as isize && src_y >= 0 && src_y < height as isize
                    {
                        let src_idx = (src_y as usize * width as usize) + src_x as usize;
                        data[target_idx] = src_data[src_idx];
                    } else {
                        data[target_idx] = Argb::new(0, 0, 0, 0);
                    }
                }
            }
        }
    }
    impl ImageAction for RotationAction {
        fn get_data(&self, data: &Vec<Argb>, height: Pixels, width: Pixels) -> Vec<Argb> {
            let mut new_data = data.clone();

            let cx = width as f32 / 2.0;
            let cy = height as f32 / 2.0;

            let theta = self.angle.as_radians() as f32;
            let cos_theta = theta.cos();
            let sin_theta = theta.sin();

            for iy in 0..height {
                let dy = iy as f32 - cy;
                for ix in 0..width {
                    let dx = ix as f32 - cx;

                    let sx = dx * cos_theta + dy * sin_theta + cx;
                    let sy = -dx * sin_theta + dy * cos_theta + cy;

                    let target_idx = (iy * width + ix) as usize;

                    let src_x = sx.round() as isize;
                    let src_y = sy.round() as isize;

                    if src_x >= 0 && src_x < width as isize && src_y >= 0 && src_y < height as isize
                    {
                        let src_idx = (src_y as usize * width as usize) + src_x as usize;
                        new_data[target_idx] = data[src_idx];
                    } else {
                        new_data[target_idx] = Argb::new(0, 0, 0, 0);
                    }
                }
            }
            new_data
        }
    }

    #[derive(Debug, PartialEq, Eq, Clone)] // Copy?
    pub struct CircleFilterAction {
        radius: Pixels,
    }
    impl CircleFilterAction {
        pub fn new(radius: Pixels) -> Self {
            Self { radius: radius }
        }
    }
    impl ImageActionMut for CircleFilterAction {
        fn apply(&self, data: &mut Vec<Argb>, height: Pixels, width: Pixels) {
            for outer in 0..height {
                for inner in 0..width {
                    let x = (inner as i32 - (width as i32 / 2)).abs() as u32;
                    let y = (outer as i32 - (height as i32 / 2)).abs() as u32;
                    if y * y + x * x > self.radius * self.radius {
                        let target_idx = (outer * width + inner) as usize;
                        data[target_idx] = Argb::new(0, 0, 0, 0);
                    }
                }
            }
        }
    }
    impl ImageAction for CircleFilterAction {
        fn get_data(&self, data: &Vec<Argb>, height: Pixels, width: Pixels) -> Vec<Argb> {
            let mut new_data = data.clone();
            for outer in 0..height {
                for inner in 0..width {
                    let x = (inner as i32 - (width as i32 / 2)).abs() as u32;
                    let y = (outer as i32 - (height as i32 / 2)).abs() as u32;
                    if y * y + x * x > self.radius * self.radius {
                        let target_idx = (outer * width + inner) as usize;
                        new_data[target_idx] = Argb::new(0, 0, 0, 0);
                    }
                }
            }
            new_data
        }
    }
}
