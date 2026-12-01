use qrcode::{Color, QrCode};

/// A QR code as a square grid of dark and light modules, ready to render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    width: usize,
    dark: Vec<bool>,
}

impl QrMatrix {
    /// Encodes `payload` as a QR code.
    ///
    /// # Errors
    ///
    /// Fails when the payload is too long to fit in any QR code version.
    pub fn encode(payload: &str) -> Result<Self, qrcode::types::QrError> {
        let code = QrCode::new(payload.as_bytes())?;
        let dark = code
            .to_colors()
            .into_iter()
            .map(|c| c == Color::Dark)
            .collect();
        Ok(Self {
            width: code.width(),
            dark,
        })
    }

    /// Number of modules on each side of the square.
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// Iterates over the rows, top to bottom; each row yields `true` for dark
    /// modules, left to right.
    pub fn rows(&self) -> impl Iterator<Item = &[bool]> {
        self.dark.chunks(self.width)
    }

    /// The code drawn in text for a terminal, two rows of modules to a
    /// line with half blocks, light on dark so it scans in a dark terminal,
    /// inside the quiet zone scanners need.
    #[must_use]
    pub fn text(&self) -> String {
        let side = self.width + 2 * QUIET_ZONE;
        // Outside the code, every module is light.
        let dark = |row: usize, column: usize| {
            let (Some(row), Some(column)) =
                (row.checked_sub(QUIET_ZONE), column.checked_sub(QUIET_ZONE))
            else {
                return false;
            };
            row < self.width && column < self.width && self.dark[row * self.width + column]
        };
        let mut text = String::new();
        for row in (0..side).step_by(2) {
            for column in 0..side {
                text.push(match (dark(row, column), dark(row + 1, column)) {
                    (false, false) => '█',
                    (false, true) => '▀',
                    (true, false) => '▄',
                    (true, true) => ' ',
                });
            }
            text.push('\n');
        }
        text
    }
}

/// Light modules around a code, on each side.
const QUIET_ZONE: usize = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_a_square_grid_with_finder_patterns() {
        let qr = QrMatrix::encode("2@pairing-ref,noise-key,identity-key,adv-secret")
            .unwrap_or_else(|e| panic!("payload should encode: {e}"));

        let rows: Vec<&[bool]> = qr.rows().collect();
        assert_eq!(rows.len(), qr.width());
        assert!(rows.iter().all(|row| row.len() == qr.width()));

        // Every QR code has a 7x7 finder pattern with a dark border in three
        // corners; check the top-left one.
        let last = qr.width() - 1;
        assert!(rows[0][0] && rows[0][6] && rows[6][0] && rows[6][6]);
        assert!(
            !rows[1][1],
            "finder pattern has a light ring inside the border"
        );
        assert!(rows[0][last], "top-right finder pattern");
        assert!(rows[last][0], "bottom-left finder pattern");
    }

    #[test]
    fn draws_in_text_with_a_light_border_and_the_top_left_finder() {
        let qr = QrMatrix::encode("2@pairing-ref").unwrap_or_else(|e| panic!("encodes: {e}"));
        let text = qr.text();
        let lines: Vec<Vec<char>> = text.lines().map(|line| line.chars().collect()).collect();
        let side = qr.width() + 2 * QUIET_ZONE;
        assert_eq!(lines.len(), side.div_ceil(2));
        assert!(lines.iter().all(|line| line.len() == side));
        assert!(lines[0].iter().all(|&c| c == '█'), "quiet zone on top");
        // Line 1 holds module rows 2 and 3: the finder's dark top edge and
        // the light ring under it, drawn as a dark top half.
        assert_eq!(lines[1][QUIET_ZONE + 1], '▄');
    }
}
