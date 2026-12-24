//! What can go wrong inside a packed file, before anybody knows in which part.

use compare_core::ReadProblem;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// This part does not hold what it should.
    Damaged,
    /// The part says it all by itself.
    Whole(ReadProblem),
}

impl Fault {
    pub fn in_part(self, name: &str) -> ReadProblem {
        match self {
            Self::Damaged => ReadProblem::Damaged {
                part: Some(name.to_owned()),
            },
            Self::Whole(problem) => problem,
        }
    }
}

impl From<ReadProblem> for Fault {
    fn from(problem: ReadProblem) -> Self {
        Self::Whole(problem)
    }
}
