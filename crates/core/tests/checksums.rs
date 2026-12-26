use hexaforge_core::{
    Snapshot,
    checksum::{
        Algorithm::{self, *},
        Crc as Params, Sum as Options, Value, calculate,
    },
};
fn check(data: &Snapshot, algorithms: &[Algorithm]) -> Vec<String> {
    calculate(data, 0..data.len(), &[], algorithms, &mut |_, _| true)
        .unwrap()
        .values
        .into_iter()
        .map(|v| v.format(false))
        .collect()
}

#[test]
fn simultaneous_digests_of_abc() {
    let source = Snapshot::bytes(b"abc".to_vec());
    let values = check(
        &source,
        &[
            Crc(Params::ISO),
            Adler32,
            Md2,
            Md4,
            Md5,
            Sha1,
            Tiger,
            Ripemd160,
            Sha256,
            Sha384,
            Sha512,
        ],
    );
    assert_eq!(
        values,
        [
            "352441C2",
            "024D0127",
            "da853b0d3f88d99b30283a69e6ded6bb",
            "a448017aaf21d8525fc10ae87aa6729d",
            "900150983cd24fb0d6963f7d28e17f72",
            "a9993e364706816aba3e25717850c26c9cd0d89d",
            "2aab1484e8c158f2bfb8c5ff41b57a525129131c957b5f93",
            "8eb208f7e05d987a9b044a8e98c6b087f15a0bfc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7",
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        ]
    );
}

fn sum(width: u8, big: bool) -> Options {
    Options {
        input_bits: width,
        output_bits: 64,
        initial: 0,
        fold: false,
        big,
    }
}
#[test]
fn partial_words_endianness_and_folding() {
    let data = Snapshot::bytes(vec![0xff, 0xff, 0x02]);
    let values = check(
        &data,
        &[
            Sum(sum(16, false)),
            Sum(sum(16, true)),
            Sum(Options {
                output_bits: 16,
                fold: true,
                ..sum(16, false)
            }),
            Sum(Options {
                output_bits: 8,
                ..sum(8, false)
            }),
        ],
    );
    assert_eq!(
        values,
        ["0000000000010001", "00000000000101FF", "0002", "00"]
    );
    let overflow = Snapshot::bytes(vec![255; 16]);
    assert_eq!(
        check(
            &overflow,
            &[Sum(Options {
                fold: true,
                initial: 1,
                ..sum(64, false)
            })]
        ),
        ["0000000000000001"]
    );
    assert_eq!(Value::Number(4095, 12).format(true), "4095");
}
#[test]
fn words_continue_across_holes_exclusions_and_chunk_boundaries() {
    let far = 5_u64 << 30;
    let data =
        Snapshot::from_regions(vec![(0, b"=a_b?".to_vec()), (far, b"+cdef".to_vec())]).unwrap();
    let algos = [Sum(sum(32, true)), Sum(sum(16, false)), Sha256];
    let actual = calculate(
        &data,
        1..far + 4,
        &[4..far + 1, 2..3, 5..12, 4..23],
        &algos,
        &mut |_, _| true,
    )
    .unwrap();
    assert_eq!(actual.bytes, 5);
    assert_eq!(
        actual
            .values
            .iter()
            .map(|v| v.format(false))
            .collect::<Vec<_>>(),
        check(&Snapshot::bytes(b"abcde".to_vec()), &algos)
    );
    let bytes = (0..300_000).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    let expected = bytes
        .chunks(3)
        .map(|word| u64::from(word[0]) << 16 | u64::from(word[1]) << 8 | u64::from(word[2]))
        .sum::<u64>();
    assert_eq!(
        check(&Snapshot::bytes(bytes), &[Sum(sum(24, true))]),
        [format!("{expected:016X}")]
    );
}
#[test]
fn empty_scope_and_interruption() {
    let data = Snapshot::repeated(vec![42], 1 << 32).unwrap();
    let r = calculate(&data, 0..0, &[], &[Sha256], &mut |_, _| true).unwrap();
    assert_eq!(
        r.values[0].format(false),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        calculate(
            &data,
            0..data.len(),
            &[],
            &[Crc(Params::ISO)],
            &mut |n, _| n < 500_000
        )
        .unwrap_err()
        .kind(),
        std::io::ErrorKind::Interrupted
    );
    assert!(calculate(&data, 0..2, &[], &[Sum(sum(0, true))], &mut |_, _| true).is_err());
}
