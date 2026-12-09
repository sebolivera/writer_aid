//! Small English and French stop lists: words often capitalised that are not names.

use std::collections::BTreeSet;
use std::sync::LazyLock;

/// Both lists, read once.
static WORDS: LazyLock<BTreeSet<&'static str>> =
    LazyLock::new(|| ENGLISH.split(' ').chain(FRENCH.split(' ')).collect());

/// English words, lowercase, separated by spaces.
const ENGLISH: &str = "\
    a about after again all also an and any are as at back be because before but by can \
    could did do does don down each even every for from had has have he her here hers him \
    his how i if in into is it its just let like maybe me miss mr mrs ms dr my no nor not \
    now of oh ok on once one only or our out over please perhaps she so some still that the \
    their them then there these they this those though through to too two under until up us \
    very was we well were what when where which while who why will with would yes yet you \
    your monday tuesday wednesday thursday friday saturday sunday january february march \
    april may june july august september october november december chapter part scene god";

/// French words, lowercase, separated by spaces.
const FRENCH: &str = "\
    à afin ainsi alors après au aucun aussi autre aux avant avec bien c ça car ce ceci cela \
    celui ces cet cette chaque chez comme comment d dans de depuis des donc dont du \
    elle elles en encore enfin entre et eux il ils j jamais je l la là le les leur leurs lui \
    m ma madame mais me même mes moi mon monsieur n ne ni non nos notre nous on ou où oui \
    par parce pas personne peut peut-être plus pour pourquoi puis qu quand que quel quelle \
    qui quoi rien s sa sans se ses si son sous t ta te tes ton tous tout toute \
    toutes très tu un une vers voici voilà vos votre vous y chapitre partie";

/// Whether `word` (lowercase) is a common word in English or French.
pub(super) fn is_stop(word: &str) -> bool {
    WORDS.contains(word)
}
