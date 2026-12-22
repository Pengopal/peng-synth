//! Invented names, emails, phone numbers and IDs. Nothing here takes any real data, so nothing real can come out.
use crate::{random::RandomSource, types::FakeKind};

const FIRST: [&str; 48] = [
    "Ada", "Amir", "Ana", "Ben", "Bilal", "Carla", "Chen", "Clara", "Dan", "Diya", "Elif", "Emma", "Femi", "Finn",
    "Grace", "Hana", "Hugo", "Ines", "Ivan", "Jade", "Jonas", "Kai", "Kofi", "Lara", "Leo", "Lin", "Luca", "Maya",
    "Mila", "Musa", "Nina", "Noah", "Olga", "Omar", "Priya", "Quinn", "Rosa", "Ravi", "Sami", "Sofia", "Tariq", "Tess",
    "Uma", "Vera", "Wei", "Yara", "Yusuf", "Zoe",
];
const LAST: [&str; 48] = [
    "Abbas", "Adeyemi", "Ali", "Andersen", "Baker", "Banerjee", "Bauer", "Castro", "Chan", "Costa", "Diaz", "Dubois",
    "Evans", "Farah", "Fischer", "Garcia", "Gill", "Haddad", "Hansen", "Hughes", "Ito", "Ivanov", "Jensen", "Kaur",
    "Khan", "Kim", "Kowalski", "Larsen", "Lee", "Lopez", "Malik", "Mensah", "Moreau", "Murphy", "Nguyen", "Novak",
    "Okafor", "Patel", "Petrov", "Rahman", "Rossi", "Santos", "Sato", "Silva", "Singh", "Tremblay", "Wong", "Yilmaz",
];

pub(crate) fn fake_column(kind: FakeKind, rows: usize, rng: &mut impl RandomSource) -> Vec<String> {
    (1..=rows).map(|n| fake(kind, n, rng)).collect()
}

fn fake(kind: FakeKind, n: usize, rng: &mut impl RandomSource) -> String {
    match kind {
        FakeKind::Sequence => n.to_string(),
        FakeKind::Name => {
            let (first, last) = name(rng);
            format!("{first} {last}")
        }
        FakeKind::Email => {
            let (first, last) = name(rng);
            // example.com is reserved, so these can never reach anyone. The number keeps each one unique.
            format!("{}.{}{n}@example.com", first.to_lowercase(), last.to_lowercase())
        }
        // 555-0100 to 555-0199 are set aside for fiction.
        FakeKind::Phone => format!("({}) 555-01{:02}", 200 + rng.index(800), rng.index(100)),
        FakeKind::Uuid => uuid(rng),
    }
}

fn name(rng: &mut impl RandomSource) -> (&'static str, &'static str) {
    let mut pick = |list: &[&'static str]| list.get(rng.index(list.len())).copied().unwrap_or_default();
    (pick(&FIRST), pick(&LAST))
}

/// A random (version 4) UUID.
fn uuid(rng: &mut impl RandomSource) -> String {
    let (high, low) = (rng.next_u64(), rng.next_u64());
    let version = (high & 0x0fff) | 0x4000;
    let variant = (low >> 48 & 0x3fff) | 0x8000;
    format!(
        "{:08x}-{:04x}-{version:04x}-{variant:04x}-{:012x}",
        high >> 32,
        high >> 16 & 0xffff,
        low & 0xffff_ffff_ffff
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::seeded;
    use std::collections::HashSet;

    fn fakes(kind: FakeKind) -> Vec<String> {
        fake_column(kind, 5000, &mut seeded(1))
    }

    #[test]
    fn emails_can_never_reach_a_real_inbox() {
        let all = fakes(FakeKind::Email);
        assert!(all.iter().all(|v| v.ends_with("@example.com") && !v.contains(' ')));
        assert_eq!(all.iter().collect::<HashSet<_>>().len(), 5000, "emails are often used as keys, so none may repeat");
    }

    #[test]
    fn phone_numbers_are_the_ones_reserved_for_fiction() {
        for v in fakes(FakeKind::Phone) {
            assert!(v.len() == 14 && v.starts_with('(') && v.get(4..12) == Some(") 555-01"), "{v}");
        }
    }

    #[test]
    fn ids_are_unique_and_well_formed() {
        assert_eq!(fakes(FakeKind::Sequence).last().unwrap(), "5000");
        let all = fakes(FakeKind::Uuid);
        assert_eq!(all.iter().collect::<HashSet<_>>().len(), 5000);
        for v in all {
            let b = v.as_bytes();
            assert!(v.len() == 36 && [8, 13, 18, 23].iter().all(|i| b[*i] == b'-'), "{v}");
            assert!(b[14] == b'4' && b"89ab".contains(&b[19]), "{v}");
        }
    }

    #[test]
    fn names_are_varied() {
        let all = fakes(FakeKind::Name);
        assert!(all.iter().all(|v| v.split(' ').count() == 2));
        assert!(all.iter().collect::<HashSet<_>>().len() > 1000);
    }
}
