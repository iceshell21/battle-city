use super::*;

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

fn painted(canvas: &PixelCanvas) -> usize {
    canvas
        .pixels()
        .chunks(4)
        .filter(|pixel| pixel[3] != 0)
        .count()
}

#[test]
fn test_draws_bullet() {
    let mut canvas = PixelCanvas::new(3, 3);
    draw_bullet(&mut canvas);
    assert!(canvas
        .pixels()
        .chunks(4)
        .all(|pixel| pixel == [0xad, 0xad, 0xad, 0xff]));
}

#[test]
fn test_draws_helmet_in_four_corners() {
    let mut canvas = PixelCanvas::new(16, 16);
    draw_helmet(&mut canvas, 0);
    assert!(painted(&canvas) > 0);
    for (min_x, min_y) in [(0, 0), (8, 0), (0, 8), (8, 8)] {
        let count = (min_x..min_x + 8)
            .flat_map(|x| (min_y..min_y + 8).map(move |y| (x, y)))
            .filter(|&(x, y)| pixel_at(&canvas, x, y)[3] != 0)
            .count();
        assert!(count > 0, "quadrant {min_x},{min_y}");
    }
    let mut second = PixelCanvas::new(16, 16);
    draw_helmet(&mut second, 1);
    assert!(painted(&second) > 0);
}

#[test]
fn test_draws_flicker_shapes() {
    let mut smallest = PixelCanvas::new(16, 16);
    draw_flicker(&mut smallest, 0);
    assert_eq!(pixel_at(&smallest, 7, 3), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&smallest, 3, 7), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&smallest, 0, 7), [0, 0, 0, 0]);

    let mut largest = PixelCanvas::new(16, 16);
    draw_flicker(&mut largest, 3);
    assert_eq!(pixel_at(&largest, 0, 7), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&largest, 7, 0), [255, 255, 255, 255]);
    assert!(painted(&largest) > painted(&smallest));
}
