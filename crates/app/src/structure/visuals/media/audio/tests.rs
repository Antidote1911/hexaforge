use super::*;

#[test]
fn pcm_range_is_aligned_bounded_and_relative_to_the_field() {
    let mut f = Audio::new(false).format;
    f.start = 1;
    f.stereo = true;
    f.rate = 8000;
    f.seconds = 1;
    assert_eq!(f.span(&(3..64003)).unwrap(), 7..32007);
    assert!(f.span(&(3..64004)).is_err());
    f.seconds = 30;
    f.rate = 192000;
    assert_eq!(f.span(&(3..24_000_003)).unwrap(), 7..8_000_007);
    f.start = u64::MAX;
    assert!(f.span(&(3..64003)).is_err());
}

#[test]
fn pcm_scaling_sign_interleaving_and_float_limits() {
    let mut f = Audio::new(true).format;
    assert_eq!(f.frames(&[0x80, 0]).unwrap(), vec![[-0.1, -0.1]]);
    f.kind = Kind::Int(3);
    f.stereo = true;
    f.volume = 100;
    assert_eq!(
        f.frames(&[0x40, 0, 0, 0x80, 0, 0]).unwrap(),
        vec![[0.5, -1.]]
    );
    f.kind = Kind::Uint(1);
    assert_eq!(f.frames(&[128, 0]).unwrap(), vec![[0., -1.]]);
    f.kind = Kind::Float(4);
    assert_eq!(f.value(&7f32.to_be_bytes()).unwrap(), 1.);
    assert!(f.value(&f32::NAN.to_be_bytes()).is_err());
    assert!(f.value(&f32::INFINITY.to_be_bytes()).is_err());
}

#[test]
fn cancelled_before_opening_a_device() {
    let error = output::play(vec![[0., 0.]], 8000, &mut |_, _| false).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Interrupted);
}
