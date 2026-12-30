// Shared bounds and .xdata encoding for verified fixed Windows ARM64 frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meta {
    Push { at: u32, upward: u32 },
    Define { at: u32, upward: u32, downward: u32 },
    Alloc { at: u32, bytes: u32 },
}
fn bad(s: &str) -> String {
    format!("Windows ARM64 unwind not qualified: {s}")
}
#[cfg(test)]
const STP_FP_LR: u32 = 0xa9bf7bfd;
#[cfg(test)]
const MOV_FP_SP: u32 = 0x910003fd;
#[cfg(test)]
const LDP_FP_LR: u32 = 0xa8c17bfd;
#[cfg(test)]
const RET_LR: u32 = 0xd65f03c0;
// The aggregate check in Cranelift includes both argument areas, all
// clobbers and fixed storage. Keep the complete frame below one 4K page.
pub(super) const FIXED_LIMIT: u32 = (1 << 11) - 16;
pub(super) fn alloc_code(out: &mut Vec<u8>, bytes: u32) {
    if bytes == 0 {
        return;
    }
    if bytes <= 496 {
        out.push((bytes / 16) as u8);
    } else {
        out.extend((0xc000 | (bytes / 16) as u16).to_be_bytes());
    }
}
// PE ARM64 .xdata, version 0, explicit epilogue scopes. Both compact
// fields must be zero when emitting an extension word.
pub(super) fn xdata_header(length: usize, count: usize, words: usize) -> Result<Vec<u8>, String> {
    if !(1..=0x3ffff).contains(&length)
        || !(1..=0xffff).contains(&count)
        || !(1..=255).contains(&words)
    {
        return Err(bad("xdata header bounds"));
    }
    let (length, count, words) = (length as u32, count as u32, words as u32);
    if count <= 31 && words <= 31 {
        return Ok((length | (count << 22) | (words << 27))
            .to_le_bytes()
            .to_vec());
    }
    let mut bytes = length.to_le_bytes().to_vec();
    bytes.extend((count | (words << 16)).to_le_bytes());
    Ok(bytes)
}
#[cfg(test)]
fn verify_simple_frame(code: &[u8], meta: &[Meta], cranelift: &[u8]) -> Result<Vec<u8>, String> {
    super::win_arm64_unwind_pair::SavedRegisters::from_metadata(meta, &[])?.verify_compiled(
        code,
        cranelift,
        &[],
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extended_scope_boundaries() {
        assert_eq!(xdata_header(1000, 31, 31).unwrap().len(), 4);
        assert_eq!(
            xdata_header(1000, 32, 1).unwrap(),
            [232, 3, 0, 0, 32, 0, 1, 0]
        );
        assert_eq!(
            xdata_header(1000, 1, 32).unwrap(),
            [232, 3, 0, 0, 1, 0, 32, 0]
        );
        assert!(xdata_header(0x40000, 1, 1).is_err());
        assert!(xdata_header(1, 65536, 1).is_err());
        assert!(xdata_header(1, 1, 256).is_err());
    }
    fn bytes(xs: &[u32]) -> Vec<u8> {
        xs.iter().flat_map(|x| x.to_le_bytes()).collect()
    }
    fn meta() -> [Meta; 3] {
        [
            Meta::Push { at: 4, upward: 16 },
            Meta::Define {
                at: 8,
                upward: 16,
                downward: 0,
            },
            Meta::Alloc { at: 12, bytes: 32 },
        ]
    }
    #[test]
    fn medium_stack_has_exact_restore_and_big_endian_operand() {
        for n in [512, 1024, 2032, 2048] {
            let mut m = meta();
            m[2] = Meta::Alloc { at: 12, bytes: n };
            let code = bytes(&[
                STP_FP_LR,
                MOV_FP_SP,
                0xd10003ff | (n << 10),
                0x910003ff | (n << 10),
                LDP_FP_LR,
                RET_LR,
            ]);
            let raw = [0xc0, (n / 16) as u8, 0xe1, 0x81];
            let result = verify_simple_frame(&code, &m, &raw);
            if n == 2048 {
                assert!(result.is_err());
                continue;
            }
            let x = result.unwrap();
            assert_eq!(&x[8..12], &raw);
            assert_eq!(&x[13..17], &[raw[0], raw[1], 0x81, 0xe4]);
            assert!(verify_simple_frame(&code, &m, &[0xc1, raw[1], 0xe1, 0x81]).is_err());
        }
    }
    #[test]
    fn explicit_nonleaf_shape_and_scope() {
        let code = bytes(&[
            STP_FP_LR, MOV_FP_SP, 0xd10083ff, 0x94000000, 0x910083ff, LDP_FP_LR, RET_LR,
        ]);
        let x = verify_simple_frame(&code, &meta(), &[2, 0xe1, 0x81, 0xff]).unwrap();
        assert_eq!(
            u32::from_le_bytes(x[..4].try_into().unwrap()),
            7 | (1 << 22) | (2 << 27)
        );
        assert_eq!(
            u32::from_le_bytes(x[4..8].try_into().unwrap()),
            4 | (4 << 22)
        );
        assert_eq!(&x[8..], &[2, 0xe1, 0x81, 0xe4, 2, 0x81, 0xe4, 0xe3]);
    }
    #[test]
    fn refuses_forged_or_uncovered_shapes() {
        let meta = meta();
        let compiler = [2, 0xe1, 0x81, 0xff];
        for code in [
            bytes(&[
                STP_FP_LR, MOV_FP_SP, 0xd10083ff, 0x94000000, 0x910043ff, LDP_FP_LR, RET_LR,
            ]),
            bytes(&[
                STP_FP_LR, MOV_FP_SP, 0xd10083ff, RET_LR, 0x910083ff, LDP_FP_LR, RET_LR,
            ]),
            bytes(&[
                STP_FP_LR, MOV_FP_SP, 0xd10083ff, 0xd10043ff, 0x910083ff, LDP_FP_LR, RET_LR,
            ]),
            bytes(&[
                STP_FP_LR, MOV_FP_SP, 0xd10083ff, 0x17fffffd, 0x910083ff, LDP_FP_LR, RET_LR,
            ]), // prologue
            bytes(&[
                STP_FP_LR, MOV_FP_SP, 0xd10083ff, 0x14000002, 0x910083ff, LDP_FP_LR, RET_LR,
            ]), // skips SP restore
            bytes(&[
                STP_FP_LR, MOV_FP_SP, 0xd10083ff, 0x14000004, 0x910083ff, LDP_FP_LR, RET_LR,
            ]), // outside
            bytes(&[
                STP_FP_LR, MOV_FP_SP, 0xd10083ff, 0x94000000, 0x910083ff, LDP_FP_LR, RET_LR,
                0xd503201f,
            ]), // trailing data
        ] {
            assert!(verify_simple_frame(&code, &meta, &compiler).is_err());
        }
        let code = bytes(&[
            STP_FP_LR, MOV_FP_SP, 0xd10083ff, 0x94000000, 0x910083ff, LDP_FP_LR, RET_LR,
        ]);
        assert!(verify_simple_frame(&code, &meta, &[1, 0xe1, 0x81, 0xff]).is_err());
    }
}
