use super::*;
use crate::transparency::from_hex;

/// The key, the name, the place and the proof of an example.
pub type Example = [&'static str; 4];

/// The examples of the draft, appendix A.3.
pub const EXAMPLES: [Example; 3] = [
    [
        "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
        "",
        "90cf1df3b703cce59e2a35b925d411164068269d7b2d29f3301c03dd757876ff66b71dda49d2de59d03450451af026798e8f81cd2e333de5cdf4f3e140fdd8ae",
        "8657106690b5526245a92b003bb079ccd1a92130477671f6fc01ad16f26f723f5e8bd1839b414219e8626d393787a192241fc442e6569e96c462f62b8079b9ed83ff2ee21c90c7c398802fdeebea4001",
    ],
    [
        "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
        "\u{72}",
        "eb4440665d3891d668e7e0fcaf587f1b4bd7fbfe99d0eb2211ccec90496310eb5e33821bc613efb94db5e5b54c70a848a0bef4553a41befc57663b56373a5031",
        "f3141cd382dc42909d19ec5110469e4feae18300e94f304590abdced48aed593f7eaf3eb2f1a968cba3f6e23b386aeeaab7b1ea44a256e811892e13eeae7c9f6ea8992557453eac11c4d5476b1f35a08",
    ],
    [
        "fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025",
        "af82",
        "645427e5d00c62a23fb703732fa5d892940935942101e456ecca7bb217c61c452118fec1219202a0edcf038bb6373241578be7217ba85a2687f7a0310b2df19f",
        "9bc0f79119cc5604bf02d23b4caede71393cedfbb191434dd016d30177ccbf80e29dc513c01c3a980e0e545bcd848222d08a6c3e3665ff5a4cab13a643bef812e284c6b2ee063a2cb4f456794723ad0a",
    ],
];

/// The third name is no text, so it stands there as hexadecimal.
fn read([key, name, place, proof]: Example) -> ([u8; 32], Vec<u8>, [u8; 64], [u8; PROOF]) {
    let name = from_hex::<2>(name).map_or_else(|| name.as_bytes().to_vec(), |bytes| bytes.to_vec());
    (from_hex(key).unwrap(), name, from_hex(place).unwrap(), from_hex(proof).unwrap())
}

#[test]
fn the_examples_of_the_draft_hold() {
    for (key, name, expected, proof) in EXAMPLES.map(read) {
        assert_eq!(place(&key, &name, &proof), Some(expected));
    }
}

#[test]
fn another_name_or_key_is_refused() {
    let [first, second, _] = EXAMPLES.map(read);
    assert_eq!(place(&second.0, b"s", &second.3), None);
    assert_eq!(place(&second.0, b"", &second.3), None);
    assert_eq!(place(&first.0, &second.1, &second.3), None);
}

#[test]
fn a_proof_with_any_bit_changed_is_refused() {
    let (key, name, _, proof) = read(EXAMPLES[1]);
    for bit in 0..PROOF * 8 {
        let mut changed = proof;
        changed[bit / 8] ^= 1 << (bit % 8);
        assert_eq!(place(&key, &name, &changed), None, "bit {bit}");
    }
}

/// The same number written in another way would make a second proof of the first.
#[test]
fn a_response_past_the_order_of_the_group_is_refused() {
    let order = from_hex::<32>("edd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010").unwrap();
    let (key, name, _, mut proof) = read(EXAMPLES[1]);
    let mut carry = 0;
    for (byte, more) in proof[48..].iter_mut().zip(order) {
        let sum = u16::from(*byte) + u16::from(more) + carry;
        *byte = sum.to_le_bytes()[0];
        carry = sum >> 8;
    }
    assert_eq!(place(&key, &name, &proof), None);
}
