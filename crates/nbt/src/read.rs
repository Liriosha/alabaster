use std::fmt;

use crate::mutf8;
use crate::tag::{Compound, Tag};

const DEFAULT_NBT_QUOTA: u64 = 2_097_152;
const UNCOMPRESSED_NBT_QUOTA: u64 = 104_857_600;
const MAX_STACK_DEPTH: u32 = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NbtError {
    UnexpectedEnd,
    InvalidTagType(u8),
    TooBig,
    TooDeep,
    NegativeLength(i32),
    MissingListType,
    MalformedString,
    RootNotCompound,
}

impl fmt::Display for NbtError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NbtError::UnexpectedEnd => write!(formatter, "NBT data ends early"),
            NbtError::InvalidTagType(id) => write!(formatter, "invalid NBT tag id {id}"),
            NbtError::TooBig => write!(formatter, "NBT data is larger than its quota"),
            NbtError::TooDeep => write!(formatter, "NBT data is nested too deep"),
            NbtError::NegativeLength(length) => write!(formatter, "negative NBT length {length}"),
            NbtError::MissingListType => {
                write!(formatter, "non-empty NBT list without an element type")
            }
            NbtError::MalformedString => {
                write!(formatter, "malformed modified UTF-8 in NBT string")
            }
            NbtError::RootNotCompound => write!(formatter, "NBT root is not a compound"),
        }
    }
}

impl std::error::Error for NbtError {}

pub struct Accounter {
    quota: u64,
    usage: u64,
    depth: u32,
    max_depth: u32,
}

impl Accounter {
    pub fn new(quota: u64) -> Accounter {
        Accounter::with_max_depth(quota, MAX_STACK_DEPTH)
    }

    pub fn with_max_depth(quota: u64, max_depth: u32) -> Accounter {
        Accounter {
            quota,
            usage: 0,
            depth: 0,
            max_depth,
        }
    }

    pub fn default_quota() -> Accounter {
        Accounter::new(DEFAULT_NBT_QUOTA)
    }

    pub fn uncompressed_quota() -> Accounter {
        Accounter::new(UNCOMPRESSED_NBT_QUOTA)
    }

    pub fn unlimited() -> Accounter {
        Accounter::new(i64::MAX as u64)
    }

    pub fn usage(&self) -> u64 {
        self.usage
    }

    fn account(&mut self, size: u64) -> Result<(), NbtError> {
        if self.usage.saturating_add(size) > self.quota {
            return Err(NbtError::TooBig);
        }
        self.usage += size;
        Ok(())
    }

    fn account_each(&mut self, size: u64, count: i32) -> Result<(), NbtError> {
        let count = u64::try_from(count).map_err(|_| NbtError::NegativeLength(count))?;
        self.account(size * count)
    }

    fn push_depth(&mut self) -> Result<(), NbtError> {
        if self.depth >= self.max_depth {
            return Err(NbtError::TooDeep);
        }
        self.depth += 1;
        Ok(())
    }
}

pub fn read_named(data: &[u8], accounter: &mut Accounter) -> Result<Compound, NbtError> {
    let mut reader = Reader {
        data,
        position: 0,
        accounter,
    };
    let type_id = reader.u8()?;
    if type_id == 0 {
        return Err(NbtError::RootNotCompound);
    }
    reader.skip_string()?;
    match reader.tag(type_id)? {
        Tag::Compound(compound) => Ok(compound),
        _ => Err(NbtError::RootNotCompound),
    }
}

pub fn read_any(data: &[u8], accounter: &mut Accounter) -> Result<Option<Tag>, NbtError> {
    let mut reader = Reader {
        data,
        position: 0,
        accounter,
    };
    match reader.u8()? {
        0 => Ok(None),
        type_id => reader.tag(type_id).map(Some),
    }
}

pub fn read_any_prefix(
    data: &[u8],
    accounter: &mut Accounter,
) -> Result<(Option<Tag>, usize), NbtError> {
    let mut reader = Reader {
        data,
        position: 0,
        accounter,
    };
    let tag = match reader.u8()? {
        0 => None,
        type_id => Some(reader.tag(type_id)?),
    };
    Ok((tag, reader.position))
}

struct Reader<'a> {
    data: &'a [u8],
    position: usize,
    accounter: &'a mut Accounter,
}

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], NbtError> {
        let end = self
            .position
            .checked_add(length)
            .ok_or(NbtError::UnexpectedEnd)?;
        let bytes = self
            .data
            .get(self.position..end)
            .ok_or(NbtError::UnexpectedEnd)?;
        self.position = end;
        Ok(bytes)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], NbtError> {
        Ok(self.take(N)?.try_into().expect("took N bytes"))
    }

    fn u8(&mut self) -> Result<u8, NbtError> {
        Ok(self.array::<1>()?[0])
    }

    fn i32(&mut self) -> Result<i32, NbtError> {
        Ok(i32::from_be_bytes(self.array()?))
    }

    fn skip_string(&mut self) -> Result<(), NbtError> {
        let length = u16::from_be_bytes(self.array()?);
        self.take(usize::from(length))?;
        Ok(())
    }

    fn string(&mut self) -> Result<(String, i32), NbtError> {
        let length = u16::from_be_bytes(self.array()?);
        let bytes = self.take(usize::from(length))?;
        let (text, units) = mutf8::decode(bytes).ok_or(NbtError::MalformedString)?;
        Ok((text, units as i32))
    }

    fn length(&mut self) -> Result<i32, NbtError> {
        let length = self.i32()?;
        if length < 0 {
            return Err(NbtError::NegativeLength(length));
        }
        Ok(length)
    }

    fn elements<const N: usize, T>(
        &mut self,
        convert: fn([u8; N]) -> T,
    ) -> Result<Vec<T>, NbtError> {
        self.accounter.account(24)?;
        let length = self.i32()?;
        self.accounter.account_each(N as u64, length)?;
        let bytes = self.take(length as usize * N)?;
        Ok(bytes
            .as_chunks::<N>()
            .0
            .iter()
            .map(|chunk| convert(*chunk))
            .collect())
    }

    fn tag(&mut self, type_id: u8) -> Result<Tag, NbtError> {
        match type_id {
            1 => {
                self.accounter.account(9)?;
                Ok(Tag::Byte(self.u8()? as i8))
            }
            2 => {
                self.accounter.account(10)?;
                Ok(Tag::Short(i16::from_be_bytes(self.array()?)))
            }
            3 => {
                self.accounter.account(12)?;
                Ok(Tag::Int(self.i32()?))
            }
            4 => {
                self.accounter.account(16)?;
                Ok(Tag::Long(i64::from_be_bytes(self.array()?)))
            }
            5 => {
                self.accounter.account(12)?;
                Ok(Tag::from_float(f32::from_be_bytes(self.array()?)))
            }
            6 => {
                self.accounter.account(16)?;
                Ok(Tag::from_double(f64::from_be_bytes(self.array()?)))
            }
            7 => Ok(Tag::ByteArray(self.elements(|[byte]: [u8; 1]| byte as i8)?)),
            8 => {
                self.accounter.account(36)?;
                let (text, units) = self.string()?;
                self.accounter.account_each(2, units)?;
                Ok(Tag::String(text))
            }
            9 => {
                self.accounter.push_depth()?;
                let list = self.list()?;
                self.accounter.depth -= 1;
                Ok(Tag::List(list))
            }
            10 => {
                self.accounter.push_depth()?;
                let compound = self.compound()?;
                self.accounter.depth -= 1;
                Ok(Tag::Compound(compound))
            }
            11 => Ok(Tag::IntArray(self.elements(i32::from_be_bytes)?)),
            12 => Ok(Tag::LongArray(self.elements(i64::from_be_bytes)?)),
            _ => Err(NbtError::InvalidTagType(type_id)),
        }
    }

    fn list(&mut self) -> Result<Vec<Tag>, NbtError> {
        self.accounter.account(36)?;
        let type_id = self.u8()?;
        let count = self.length()?;
        if type_id == 0 && count > 0 {
            return Err(NbtError::MissingListType);
        }
        self.accounter.account_each(4, count)?;
        let remaining = self.data.len() - self.position;
        let mut list = Vec::with_capacity((count as usize).min(remaining));
        for _ in 0..count {
            let element = match self.tag(type_id)? {
                Tag::Compound(compound) => {
                    compound.into_wrapped_value().unwrap_or_else(Tag::Compound)
                }
                other => other,
            };
            list.push(element);
        }
        Ok(list)
    }

    fn compound(&mut self) -> Result<Compound, NbtError> {
        self.accounter.account(48)?;
        let mut compound = Compound::new();
        loop {
            let type_id = self.u8()?;
            if type_id == 0 {
                return Ok(compound);
            }
            let (key, units) = self.string()?;
            self.accounter.account(28)?;
            self.accounter.account_each(2, units)?;
            let tag = self.tag(type_id)?;
            if compound.insert(key, tag).is_none() {
                self.accounter.account(36)?;
            }
        }
    }
}
