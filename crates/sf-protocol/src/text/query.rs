use super::*;

impl TextBuffer {
    pub fn char_to_utf16_offset(&self, char_index: usize) -> Result<usize, TextError> {
        if char_index > self.text.len_chars() {
            return Err(TextError::new("文字位置が文書範囲外です"));
        }
        Ok(self
            .text
            .slice(..char_index)
            .chars()
            .map(char::len_utf16)
            .sum())
    }

    pub fn utf16_offset_to_char(&self, offset: usize) -> Result<usize, TextError> {
        let mut utf16 = 0usize;
        for (char_index, ch) in self.text.chars().enumerate() {
            if utf16 == offset {
                return Ok(char_index);
            }
            utf16 += ch.len_utf16();
            if utf16 > offset {
                return Err(TextError::new(
                    "UTF-16位置がサロゲートペアの途中を指しています",
                ));
            }
        }
        if utf16 == offset {
            Ok(self.text.len_chars())
        } else {
            Err(TextError::new("UTF-16位置が文書範囲外です"))
        }
    }
    pub fn find(&self, query: &str, case_sensitive: bool) -> Vec<Range<usize>> {
        if query.is_empty() {
            return Vec::new();
        }
        let text = self.text.to_string();
        if case_sensitive {
            return text
                .match_indices(query)
                .map(|(start_byte, matched)| {
                    let end_byte = start_byte + matched.len();
                    let start = text[..start_byte].chars().count();
                    let end = start + text[start_byte..end_byte].chars().count();
                    start..end
                })
                .collect();
        }

        let needle = query.to_lowercase();
        let chars = text.chars().collect::<Vec<_>>();
        let mut matches = Vec::new();
        for start in 0..chars.len() {
            let mut candidate = String::new();
            for (relative_end, ch) in chars[start..].iter().enumerate() {
                candidate.extend(ch.to_lowercase());
                if candidate == needle {
                    matches.push(start..start + relative_end + 1);
                    break;
                }
                if !needle.starts_with(&candidate) {
                    break;
                }
            }
        }
        matches
    }
}
