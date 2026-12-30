//! Everybody and every place is named out of Shakespeare. The four lords' names are kept for them alone.
use crate::util::Rng;

const F: &[&str] = &[
    "Adriana", "Alice", "Andromache", "Anne", "Audrey", "Barbary", "Beatrice", "Bianca", "Blanche", "Bridget", "Calpurnia", "Cassandra", "Celia", "Ceres", "Charmian", "Cicely", "Cleopatra", "Constance",
    "Cordelia", "Cressida", "Desdemona", "Diana", "Dido", "Dionyza", "Doll", "Dorcas", "Eleanor", "Elizabeth", "Emilia", "Francisca", "Gertrude", "Gillian", "Goneril", "Hecate", "Hecuba", "Helen", "Helena",
    "Hermia", "Hermione", "Hero", "Hippolyta", "Imogen", "Iras", "Iris", "Isabel", "Isabella", "Jane", "Jaquenetta", "Jessica", "Joan", "Julia", "Juliet", "Juno", "Kate", "Katharina", "Katharine", "Lavinia",
    "Lucetta", "Luciana", "Lucrece", "Lychorida", "Mab", "Margaret", "Margery", "Maria", "Marian", "Mariana", "Marina", "Maudlin", "Miranda", "Mopsa", "Nell", "Nerissa", "Octavia", "Olivia", "Ophelia",
    "Patience", "Paulina", "Perdita", "Phebe", "Philomel", "Phrynia", "Regan", "Rosalind", "Rosaline", "Silvia", "Susan", "Sycorax", "Tamora", "Thaisa", "Thisbe", "Timandra", "Titania", "Ursula", "Valeria",
    "Viola", "Violenta", "Virgilia", "Volumnia",
];
const M: &[&str] = &[
    "Aaron", "Abraham", "Achilles", "Adam", "Aeneas", "Agamemnon", "Agrippa", "Ajax", "Alcibiades", "Alonso", "Andrew", "Angelo", "Antigonus", "Antipholus", "Antonio", "Antony", "Apemantus", "Archidamus",
    "Ariel", "Arthur", "Arviragus", "Autolycus", "Balthasar", "Banquo", "Baptista", "Bassanio", "Bassianus", "Benedick", "Benvolio", "Bernardo", "Bertram", "Biondello", "Boyet", "Brabantio", "Brutus",
    "Caesar", "Caliban", "Camillo", "Cassio", "Cassius", "Cato", "Chiron", "Cicero", "Cinna", "Claudio", "Claudius", "Cleomenes", "Cloten", "Corin", "Coriolanus", "Cornelius", "Cymbeline", "Davy", "Demetrius",
    "Diomedes", "Dion", "Donalbain", "Dromio", "Duncan", "Edgar", "Edmund", "Egeon", "Egeus", "Enobarbus", "Escalus", "Fabian", "Ferdinand", "Feste", "Flavius", "Fleance", "Florizel", "Fortinbras", "Francis",
    "Francisco", "Frederick", "Gonzalo", "Gratiano", "Gremio", "Grumio", "Guiderius", "Guildenstern", "Hector", "Helenus", "Helicanus", "Henry", "Horatio", "Hortensio", "Hugh", "Humphrey", "Iachimo", "Jaques",
    "John", "Laertes", "Lafew", "Launce", "Launcelot", "Laurence", "Lear", "Leonardo", "Leonato", "Leonatus", "Leontes", "Lodovico", "Longaville", "Lorenzo", "Lucentio", "Lucio", "Lucius", "Lucullus",
    "Lysander", "Lysimachus", "Malcolm", "Malvolio", "Mamillius", "Marcellus", "Mardian", "Menelaus", "Menenius", "Mercutio", "Montano", "Nestor", "Nicholas", "Oberon", "Octavius", "Oliver", "Orlando",
    "Orsino", "Osric", "Oswald", "Othello", "Pandarus", "Paris", "Parolles", "Patroclus", "Pericles", "Peter", "Petruchio", "Philario", "Philostrate", "Pisanio", "Polixenes", "Polonius", "Pompey", "Posthumus",
    "Priam", "Prospero", "Proteus", "Puck", "Reynaldo", "Richard", "Robin", "Roderigo", "Romeo", "Rosencrantz", "Salarino", "Sampson", "Sebastian", "Silvius", "Solanio", "Stephano", "Thersites", "Theseus",
    "Timon", "Titus", "Toby", "Tranio", "Trinculo", "Troilus", "Tubal", "Tybalt", "Ulysses", "Valentine", "Vincentio", "Yorick",
];
const S: &[&str] = &[
    "Abhorson", "Aguecheek", "Angus", "Armado", "Bardolph", "Barnardine", "Barnes", "Bates", "Belch", "Bevis", "Blunt", "Bottom", "Brakenbury", "Brook", "Buckingham", "Bullcalf", "Bushy", "Cade", "Caithness",
    "Caius", "Cambio", "Caper", "Capulet", "Catesby", "Clifford", "Cobweb", "Copperspur", "Costard", "Court", "Cranmer", "Cromwell", "Curtis", "Dogberry", "Double", "Dull", "Dumbe", "Elbow", "Evans", "Exeter",
    "Falstaff", "Fang", "Feeble", "Fenton", "Fitzwater", "Flute", "Fluellen", "Ford", "Forthright", "Froth", "Gadshill", "Gardiner", "Gargrave", "Glendower", "Gobbo", "Goodfellow", "Gower", "Greene", "Grey",
    "Grindstone", "Halfcan", "Hastings", "Herne", "Holland", "Holofernes", "Hopkins", "Horner", "Hotspur", "Hume", "Iden", "Jamy", "Jourdain", "Keepdown", "Lancaster", "Lennox", "Lovell", "Lucy", "Macduff",
    "Macmorris", "Martext", "Menteith", "Minola", "Montague", "Mortimer", "Moth", "Mouldy", "Mowbray", "Mustardseed", "Naps", "Nightwork", "Norfolk", "Nym", "Oatcake", "Overdone", "Page", "Peaseblossom",
    "Percy", "Perkes", "Peto", "Pickbone", "Pimpernell", "Pinch", "Pistol", "Poins", "Potpan", "Pudding", "Quickly", "Quince", "Ratcliffe", "Rash", "Ross", "Rugby", "Scales", "Scroop", "Seacole", "Seyton",
    "Shadow", "Shallow", "Shylock", "Silence", "Simpcox", "Simple", "Siward", "Slender", "Sly", "Smooth", "Snare", "Sneak", "Snout", "Snug", "Squele", "Stafford", "Stanley", "Starveling", "Stockfish", "Sugarsop",
    "Surecard", "Talbot", "Tearsheet", "Threepile", "Thump", "Tisick", "Touchstone", "Turf", "Tyrrel", "Vaughan", "Vaux", "Verges", "Vernon", "Visor", "Wart", "Westmoreland", "Whitmore", "Williams", "Worcester",
];
const V: &[&str] = &[
    "Actium", "Agincourt", "Alexandria", "Angiers", "Antioch", "Antium", "Arden", "Athens", "Bangor", "Barnet", "Belmont", "Berkeley", "Birnam", "Bohemia", "Bordeaux", "Bosworth", "Burgundy", "Burton Heath", "Calais",
    "Cawdor", "Cirencester", "Colmekill", "Corioli", "Coventry", "Cyprus", "Datchet", "Daventry", "Dover", "Dunsinane", "Dunsmore", "Eastcheap", "Elsinore", "Ephesus", "Fife", "Flint", "Florence", "Forres",
    "Frogmore", "Gad's Hill", "Gaultree", "Glamis", "Gloucester", "Harfleur", "Holmedon", "Illyria", "Inverness", "Kenilworth", "Lancaster", "Ludlow", "Mantua", "Marseilles", "Messina", "Milan", "Milford Haven", "Mytilene",
    "Naples", "Navarre", "Northampton", "Orleans", "Padua", "Pentapolis", "Philippi", "Pisa", "Pomfret", "Ravenspurgh", "Rochester", "Rome", "Rouen", "Rousillon", "Saint Albans", "Sandal", "Sardis", "Scone",
    "Shrewsbury", "Sicilia", "Smithfield", "Southam", "Southampton", "Stony Stratford", "Swinstead", "Syracuse", "Tamworth", "Tarsus", "Tewkesbury", "Towton", "Troy", "Tunis", "Tyre", "Venice", "Verona",
    "Vienna", "Wakefield", "Warkworth", "Wincot", "Windsor", "York",
];

pub fn first(r: &mut Rng, female: bool) -> String {
    r.pick(if female { F } else { M }).to_string()
}
/// A family name nobody on the land has, or, when they are used up, one that is new to the village: people who share one
/// count as kin and do not marry.
pub fn sur(r: &mut Rng, taken: impl Fn(&str) -> bool, here: impl Fn(&str) -> bool) -> String {
    let all = S.iter().all(|n| taken(n));
    fresh(r, S, |n| if all { here(n) } else { taken(n) })
}
pub fn village(r: &mut Rng, taken: impl Fn(&str) -> bool) -> String {
    fresh(r, V, taken)
}
fn fresh(r: &mut Rng, of: &[&str], taken: impl Fn(&str) -> bool) -> String {
    let free: Vec<&str> = of.iter().copied().filter(|n| !taken(n)).collect();
    r.pick(if free.is_empty() { of } else { &free }).to_string()
}

#[cfg(test)]
#[test]
fn names_are_told_apart() {
    for l in [F, M, S, V] {
        for (i, n) in l.iter().enumerate() {
            assert!(!l[..i].contains(n), "{n} is there twice");
            assert!(n.is_ascii() && n.len() >= 3, "{n}");
            assert!(!super::REALM_NAMES.contains(n), "{n} is a lord");
        }
    }
    let mut r = Rng::new(1);
    let mut all: Vec<String> = vec![];
    for _ in 0..S.len() {
        let n = sur(&mut r, |n| all.iter().any(|a| a == n), |_| false);
        assert!(!all.contains(&n));
        all.push(n);
    }
    assert!(sur(&mut r, |_| true, |n| n != "Bottom") == "Bottom");
    sur(&mut r, |_| true, |_| true);
}
