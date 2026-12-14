use std::sync::LazyLock;

fn unpack(bytes: &[u8]) -> Vec<u8> {
    miniz_oxide::inflate::decompress_to_vec(bytes).expect("invalid bundled Inter font")
}

pub static REGULAR: LazyLock<Vec<u8>> =
    LazyLock::new(|| unpack(include_bytes!(concat!(env!("OUT_DIR"), "/Regular.deflate"))));
pub static MEDIUM: LazyLock<Vec<u8>> =
    LazyLock::new(|| unpack(include_bytes!(concat!(env!("OUT_DIR"), "/Medium.deflate"))));
pub static SEMIBOLD: LazyLock<Vec<u8>> = LazyLock::new(|| {
    unpack(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/SemiBold.deflate"
    )))
});

#[test]
fn bundled_fonts_match_originals() {
    assert_eq!(
        REGULAR.as_slice(),
        include_bytes!("../assets/fonts/Inter-Regular.ttf")
    );
    assert_eq!(
        MEDIUM.as_slice(),
        include_bytes!("../assets/fonts/Inter-Medium.ttf")
    );
    assert_eq!(
        SEMIBOLD.as_slice(),
        include_bytes!("../assets/fonts/Inter-SemiBold.ttf")
    );
}
