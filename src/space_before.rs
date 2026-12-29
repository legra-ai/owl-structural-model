//! [`SpaceBefore`]: the white space since the last token or comment.

/// Counts white space, which can come in any pieces.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SpaceBefore {
    /// The line breaks.
    pub(crate) breaks: usize,
    /// The characters since the last line break.
    pub(crate) indent: u32,
    /// The last byte was a carriage return.
    is_after_return: bool,
}

impl SpaceBefore {
    /// The first line of a document has nothing before it.
    pub(crate) const START: Self = Self {
        breaks: 1,
        indent: 0,
        is_after_return: false,
    };

    /// These bytes come, all of them white space. The syntaxes of OWL have only
    /// white space of one byte. `\r\n` is one line break, and so are `\r` and
    /// `\n` alone.
    pub(crate) fn pass(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            let is_return = byte == b'\r';
            if is_return || byte == b'\n' {
                self.breaks += usize::from(is_return || !self.is_after_return);
                self.indent = 0;
            } else {
                self.indent = self.indent.saturating_add(1);
            }
            self.is_after_return = is_return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SpaceBefore;

    #[test]
    fn a_very_long_indentation_stops_at_the_largest_number() {
        let mut space = SpaceBefore {
            indent: u32::MAX - 1,
            ..SpaceBefore::START
        };
        for _ in 0..3 {
            space.pass(b" ");
            assert_eq!(space.indent, u32::MAX);
        }
        space.pass(b"\n ");
        assert_eq!((space.breaks, space.indent), (2, 1));
    }
}
