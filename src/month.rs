/// A month of the year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Month {
    January = 1,
    February,
    March,
    April,
    May,
    June,
    July,
    August,
    September,
    October,
    November,
    December,
}

impl Month {
    /// Month number, 1 for January to 12 for December.
    pub fn number(self) -> u8 {
        self as u8
    }
}

/// From a month number, 1 to 12. Any other number is returned as the error.
impl TryFrom<u8> for Month {
    type Error = u8;

    fn try_from(number: u8) -> Result<Self, u8> {
        Ok(match number {
            1 => Self::January,
            2 => Self::February,
            3 => Self::March,
            4 => Self::April,
            5 => Self::May,
            6 => Self::June,
            7 => Self::July,
            8 => Self::August,
            9 => Self::September,
            10 => Self::October,
            11 => Self::November,
            12 => Self::December,
            _ => return Err(number),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_to_and_from_numbers() {
        for number in 1..=12 {
            assert_eq!(Month::try_from(number).map(Month::number), Ok(number));
        }
        assert_eq!(Month::try_from(0), Err(0));
        assert_eq!(Month::try_from(13), Err(13));
    }
}
