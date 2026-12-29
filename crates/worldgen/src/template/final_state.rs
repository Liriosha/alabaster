use calcite_brigadier::StringReader;
use calcite_data::{Block, BlockState, identifier};
use calcite_nbt::Tag;
use calcite_snbt::Problem;

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn skip_whitespace(&mut self) {
        while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    fn take_while(&mut self, allowed: impl Fn(u8) -> bool) -> &str {
        let start = self.at;
        while self.peek().is_some_and(&allowed) {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at]).unwrap_or("")
    }

    fn string(&mut self) -> Option<String> {
        match self.peek() {
            Some(quote @ (b'"' | b'\'')) => {
                self.at += 1;
                let mut out = String::new();
                let mut escaped = false;
                while let Some(byte) = self.peek() {
                    self.at += 1;
                    match byte {
                        b'\\' if !escaped => escaped = true,
                        _ if byte == quote && !escaped => return Some(out),
                        _ => {
                            out.push(char::from(byte));
                            escaped = false;
                        }
                    }
                }
                None
            }
            _ => Some(
                self.take_while(|byte| {
                    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'+')
                })
                .to_owned(),
            ),
        }
    }
}

fn properties(reader: &mut Reader, mut state: BlockState) -> Option<BlockState> {
    let block = state.block();
    let mut seen = Vec::new();
    reader.at += 1;
    reader.skip_whitespace();
    while reader.peek().is_some_and(|byte| byte != b']') {
        reader.skip_whitespace();
        let name = reader.string()?;
        let property = block.property(&name)?;
        if seen.contains(&name) {
            return None;
        }
        reader.skip_whitespace();
        if reader.peek() != Some(b'=') {
            return None;
        }
        reader.at += 1;
        reader.skip_whitespace();
        let value = reader.string()?;
        state = state.with_named(property.name(), &value)?;
        seen.push(name);
        reader.skip_whitespace();
        match reader.peek() {
            Some(b',') => reader.at += 1,
            Some(b']') => break,
            _ => return None,
        }
    }
    (reader.peek() == Some(b']')).then_some(state)
}

pub fn parse_for_block(text: &str) -> Option<BlockState> {
    let mut reader = Reader {
        text: text.as_bytes(),
        at: 0,
    };
    let raw = reader.take_while(|byte| {
        byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || matches!(byte, b'_' | b'-' | b'.' | b':' | b'/')
    });
    let id = identifier::read(raw).ok()?;
    let mut state = Block::from_name(&id)?.default_state();
    if reader.peek() == Some(b'[') {
        state = properties(&mut reader, state)?;
        reader.at += 1;
    }
    if reader.peek() == Some(b'{') && !is_compound(text, reader.at) {
        return None;
    }
    Some(state)
}

fn is_compound(text: &str, at: usize) -> bool {
    let mut reader = StringReader::new(text);
    reader.set_cursor(at);
    matches!(
        calcite_snbt::parse::<Problem>(&mut reader),
        Ok(Tag::Compound(_))
    )
}
