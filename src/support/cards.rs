// Display formatting only. An account's ownership and acceptance aren't inferred
// from its length or issuer and must be checked by the author before packaging.
fn display(value: &str) -> Option<String> {
    let mut formatted = String::with_capacity(19);
    let mut count = 0;
    for byte in value.bytes() {
        match byte {
            b' ' | b'-' => continue,
            b'0'..=b'9' if count < 16 => {
                if matches!(count, 4 | 8 | 12) {
                    formatted.push(' ');
                }
                formatted.push(char::from(byte));
                count += 1;
            }
            _ => return None,
        }
    }
    (count == 16).then_some(formatted)
}

pub fn prepare(values: [Option<&str>; 3]) -> Option<[String; 3]> {
    let [vtb, sber, freedom] = values;
    Some([display(vtb?)?, display(sber?)?, display(freedom?)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_set_of_three_well_formed_fields_is_visible() {
        let fake = "0".repeat(16);
        let valid = Some(fake.as_str());
        assert!(prepare([None; 3]).is_none());
        let invalid = [
            "0".repeat(15),
            "1".repeat(17),
            "x".repeat(16),
            format!("{fake}\n"),
            format!("{fake}\0"),
            String::new(),
        ];
        for i in 0..3 {
            let mut fields = [valid; 3];
            fields[i] = None;
            assert!(prepare(fields).is_none());
            for value in &invalid {
                fields[i] = Some(value);
                assert!(prepare(fields).is_none());
            }
        }
    }

    #[test]
    fn order_and_leading_zeroes_survive_formatting() {
        let zero = "0".repeat(16);
        let ones = ["1111"; 4].join("-");
        let twos = ["2222"; 4].join(" ");
        let result = prepare([Some(&zero), Some(&ones), Some(&twos)]).unwrap();
        for (row, digit) in result.iter().zip(["0", "1", "2"]) {
            assert_eq!(row, &vec![digit.repeat(4); 4].join(" "));
        }
    }
}
