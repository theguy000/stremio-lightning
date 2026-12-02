use super::*;

#[test]
fn the_logo_decodes_and_is_drawn() {
    let (pixels, width, height) = decode().expect("the embedded logo is a valid PNG");
    assert_eq!((width, height), (128, 128));
    let drawn = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] > 0)
        .count();
    assert!(
        drawn > (128 * 128 / 3),
        "only {drawn} of 16384 pixels are drawn: assets/icons/128x128.png is not the logo"
    );
}

#[test]
fn winit_accepts_the_logo() {
    let icon = icon();
    assert!(icon.is_ok(), "winit rejected the logo: {:?}", icon.err());
}
