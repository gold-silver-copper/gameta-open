//! Measured masses of nuclides (of the neutral atom, the neutron alone), as the pinned atomic-masses
//! appendix of OpenStax College Physics 2e prints them (`openstax:college-physics-2e:m42699`); a test
//! reads the pinned file and finds each. Fission fragments the appendix lacks come from University
//! Physics volume 3's section on fission (`openstax:university-physics-volume-3:m58611`), which prints
//! them in its worked example and problems. Nuclides of the decay chains neither prints, and every
//! measured half-life, come from each nuclide's pinned Wikidata item (its "mass" and "half-life"
//! statements, CC0). Each β transition's log ft, a measured property of its nucleus, comes from its
//! pinned ENSDF decay dataset (`nndc:ensdf:..`, evaluated by the US Nuclear Data Program and
//! served by the NNDC). Names and numbers only.

use crate::units::{
    Dalton, Day, Hour, MegaelectronVolt, Microsecond, Minute, Percent, Pure, Q, Second, Year,
};

/// A nuclide: its protons `z`, its nucleons `a`, its element's symbol and its mass as printed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nuclide {
    pub z: u32,
    pub a: u32,
    pub symbol: &'static str,
    /// The atomic mass in u, as the source prints it (its digits grouped in threes).
    pub printed: &'static str,
}

impl Nuclide {
    /// The mass of the neutral atom (the neutron for z = 0).
    pub fn mass(&self) -> Q<Dalton> {
        let digits: String = self
            .printed
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        Q::new(digits.parse().unwrap_or(f64::NAN))
    }
}

/// The nuclide with `z` protons and `a` nucleons, if either table has it.
pub fn nuclide(z: u32, a: u32) -> Option<Nuclide> {
    NUCLIDES
        .iter()
        .chain(FRAGMENTS)
        .chain(ITEMS.iter().map(|(n, _)| n))
        .copied()
        .find(|n| n.z == z && n.a == a)
}

/// Nuclides neither book prints, each with the Wikidata item whose "mass" statement gives it
/// (in u, as the item writes it).
pub const ITEMS: &[(Nuclide, &str)] = &[
    (nu(84, 212, "Po", "211.988867896"), "Q18888372"),
    (nu(84, 214, "Po", "213.995201208"), "Q18888379"),
    (nu(84, 216, "Po", "216.001913506"), "Q18888381"),
    (nu(84, 218, "Po", "218.008971502"), "Q18888391"),
    (nu(82, 214, "Pb", "213.999803788"), "Q18888066"),
    (nu(86, 220, "Rn", "220.011392534"), "Q3280563"),
    (nu(88, 224, "Ra", "224.020210453"), "Q4387319"),
    (nu(88, 228, "Ra", "228.031068657"), "Q4387322"),
    (nu(90, 230, "Th", "230.033132358"), "Q14755481"),
    (nu(90, 231, "Th", "231.036302853"), "Q14630529"),
    (nu(90, 234, "Th", "234.04359986"), "Q17747403"),
    (nu(92, 234, "U", "234.04095037"), "Q2153640"),
    (nu(94, 238, "Pu", "238.04955825"), "Q2663606"),
    (nu(94, 240, "Pu", "240.053811812"), "Q2330653"),
    (nu(96, 244, "Cm", "244.062750694"), "Q3007678"),
    // The superallowed β+ emitters and aluminium-26's daughter.
    (nu(6, 10, "C", "10.016853218"), "Q3658304"),
    (nu(8, 14, "O", "14.008596706"), "Q1909461"),
    (nu(13, 26, "Al", "25.986891863"), "Q1985521"),
    (nu(12, 26, "Mg", "25.982592971"), "Q13808814"),
    // Iodine-131's daughter.
    (nu(54, 131, "Xe", "130.905084136"), "Q2501965"),
    // Lead-214's daughter.
    (nu(83, 214, "Bi", "213.998710938"), "Q18888217"),
];

/// The unit a half-life is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Per {
    Microsecond,
    Second,
    Minute,
    Hour,
    Day,
    Year,
}

/// A half-life as measured, written in a pinned Wikidata item's "half-life" statement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    pub z: u32,
    pub a: u32,
    /// The number as the item writes it.
    pub printed: &'static str,
    pub unit: Per,
    /// The item.
    pub item: &'static str,
}

impl Per {
    /// `printed` of this unit, in seconds.
    fn seconds(self, printed: &str) -> Q<Second> {
        let n = printed.parse().unwrap_or(f64::NAN);
        match self {
            Per::Microsecond => Q::<Microsecond>::new(n).to(),
            Per::Second => Q::new(n),
            Per::Minute => Q::<Minute>::new(n).to(),
            Per::Hour => Q::<Hour>::new(n).to(),
            Per::Day => Q::<Day>::new(n).to(),
            Per::Year => Q::<Year>::new(n).to(),
        }
    }
}

impl Measured {
    /// The half-life, in seconds.
    pub fn half_life(&self) -> Q<Second> {
        self.unit.seconds(self.printed)
    }
}

/// What a β transition sends out: an electron (β−) or a positron (β+; electron capture competes,
/// and the branch counts the positrons only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emits {
    Electron,
    Positron,
}

/// A β transition as its pinned ENSDF decay dataset evaluates it: the parent at its level, its
/// half-life, the daughter's level the transition feeds, that branch's share and its log ft (the
/// comparative half-life ft, in seconds, as a base-10 logarithm), a measured property of the
/// nucleus, never the model's. Every field as the dataset prints it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beta {
    pub z: u32,
    pub a: u32,
    pub emits: Emits,
    /// The parent's level, in keV (0 for its ground state; aluminium-26's isomer is not).
    pub parent_level: &'static str,
    pub half_life: &'static str,
    pub unit: Per,
    /// The daughter's level fed, in keV.
    pub level: &'static str,
    /// The branch's share, in percent.
    pub branch: &'static str,
    pub log_ft: &'static str,
    /// The forbiddenness as printed: empty when allowed or not unique, `1U` first-forbidden unique, ...
    pub unique: &'static str,
    /// The dataset: `corpus/nndc/{file}.html`, source `nndc:ensdf:{file}`.
    pub file: &'static str,
}

const KEV: Q<MegaelectronVolt> = Q::new(1e-3);

impl Beta {
    /// The parent's measured half-life (of all its branches), in seconds.
    pub fn half_life(&self) -> Q<Second> {
        self.unit.seconds(self.half_life)
    }

    /// The comparative half-life ft, measured: 10 to the log ft, in seconds.
    pub fn ft(&self) -> Q<Second> {
        Q::new(10f64.powf(self.log_ft.parse().unwrap_or(f64::NAN)))
    }

    /// The parent's level above its ground state.
    pub fn parent_level(&self) -> Q<MegaelectronVolt> {
        KEV * self.parent_level.parse().unwrap_or(f64::NAN)
    }

    /// The daughter's level the transition feeds, above its ground state.
    pub fn level(&self) -> Q<MegaelectronVolt> {
        KEV * self.level.parse().unwrap_or(f64::NAN)
    }

    /// The share of the parent's decays that take this branch.
    pub fn branch(&self) -> Q<Pure> {
        Q::new(self.branch.parse::<f64>().unwrap_or(f64::NAN) / 100.)
    }
}

#[allow(clippy::too_many_arguments)]
const fn beta(
    (z, a, emits): (u32, u32, Emits),
    parent_level: &'static str,
    (half_life, unit): (&'static str, Per),
    level: &'static str,
    branch: &'static str,
    log_ft: &'static str,
    unique: &'static str,
    file: &'static str,
) -> Beta {
    Beta {
        z,
        a,
        emits,
        parent_level,
        half_life,
        unit,
        level,
        branch,
        log_ft,
        unique,
        file,
    }
}

use Emits::{Electron, Positron};

/// The β transitions the decay model needs: carbon-14 (dating) first, then the emitters of
/// medicine and the laboratory (each its strongest branch), the three superallowed 0+ to 0+
/// transitions (oxygen-14, carbon-10, aluminium-26's isomer), whose ft the model computes, and
/// radon's β daughters lead-214 and bismuth-214, every branch of 1 % or more.
#[rustfmt::skip]
pub const BETA: &[Beta] = &[
    beta((6, 14, Electron), "0", ("5700", Per::Year), "0", "100", "9.040", "", "14C"),
    beta((1, 3, Electron), "0.0", ("12.32", Per::Year), "0.0", "100.0", "3.0524", "", "3H"),
    beta((15, 32, Electron), "0", ("14.266", Per::Day), "0", "100", "7.8999", "", "32P"),
    beta((27, 60, Electron), "0.0", ("1925.28", Per::Day), "2505.748", "99.88", "7.512", "", "60Co"),
    beta((38, 90, Electron), "0", ("28.91", Per::Year), "0", "100", "9.4", "1U", "90Sr"),
    beta((39, 90, Electron), "0", ("64.05", Per::Hour), "0", "99.9885", "9.2240", "1U", "90Y"),
    beta((53, 131, Electron), "0.0", ("8.0252", Per::Day), "364.490", "89.6", "6.643", "", "131I"),
    beta((11, 24, Electron), "0", ("14.956", Per::Hour), "4122.844", "99.867", "6.12", "", "24Na"),
    beta((19, 40, Electron), "0", ("1.248E+9", Per::Year), "0", "89.28", "20.75", "3U", "40K"),
    beta((9, 18, Positron), "0", ("109.77", Per::Minute), "0", "96.73", "3.5700", "", "18F"),
    beta((11, 22, Positron), "0.0", ("2.6018", Per::Year), "1274.53", "89.90", "7.41", "", "22Na"),
    beta((8, 14, Positron), "0", ("70.606", Per::Second), "2312.798", "99.249", "3.4825", "", "14O"),
    beta((6, 10, Positron), "0.0", ("19.290", Per::Second), "1740.05", "1.4601", "3.4829", "", "10C"),
    beta((13, 26, Positron), "228.305", ("6.3460", Per::Second), "0", "99.9176", "3.48281", "", "26mAl"),
    // Radon's daughters in the uranium chain, every branch of 1 % or more.
    beta((82, 214, Electron), "0.0", ("27.06", Per::Minute), "0.0", "12.7", "6.26", "", "214Pb"),
    beta((82, 214, Electron), "0.0", ("27.06", Per::Minute), "295.2236", "39.0", "5.250", "", "214Pb"),
    beta((82, 214, Electron), "0.0", ("27.06", Per::Minute), "351.9323", "44.5", "5.07", "", "214Pb"),
    beta((82, 214, Electron), "0.0", ("27.06", Per::Minute), "533.672", "1.063", "6.23", "", "214Pb"),
    beta((82, 214, Electron), "0.0", ("27.06", Per::Minute), "838.994", "2.75", "4.43", "", "214Pb"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "0.0", "19.2", "7.872", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "1377.681", "7.22", "7.374", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "1543.370", "3.09", "7.593", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "1729.613", "17.55", "6.654", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "1764.520", "16.90", "6.634", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "1847.446", "8.16", "6.859", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "1890.306", "1.589", "7.521", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "1994.639", "1.192", "7.522", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "2010.831", "1.433", "7.422", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "2017.315", "2.460", "7.179", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "2118.535", "4.33", "6.801", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "2204.103", "5.56", "6.573", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "2447.701", "2.78", "6.478", "", "214Bi"),
    beta((83, 214, Electron), "0.0", ("19.71", Per::Minute), "2482.460", "1.28", "6.75", "", "214Bi"),
];

/// The percent of an element's atoms that are each stable nuclide, as the atomic-masses
/// appendix prints it beside the nuclide's mass: (z, a, percent).
pub const ABUNDANCES: &[(u32, u32, &str)] = &[
    (1, 1, "99.985"),
    (1, 2, "0.015"),
    (6, 12, "98.90"),
    (6, 13, "1.10"),
    (7, 14, "99.63"),
    (7, 15, "0.37"),
    (8, 16, "99.76"),
    (8, 18, "0.200"),
    (11, 23, "100"),
    (17, 35, "75.77"),
    (17, 37, "24.23"),
    (29, 63, "69.17"),
    (29, 65, "30.83"),
    (47, 107, "51.84"),
    (47, 109, "48.16"),
    (79, 197, "100"),
];

/// The percent of its element's atoms the nuclide (z, a) is, if the appendix prints it.
pub fn abundance(z: u32, a: u32) -> Option<Q<Percent>> {
    let (_, _, p) = ABUNDANCES.iter().find(|(x, y, _)| *x == z && *y == a)?;
    Some(Q::new(p.parse().unwrap_or(f64::NAN)))
}

/// Every β branch pinned for the nuclide (z, a).
pub fn branches_of(z: u32, a: u32) -> impl Iterator<Item = &'static Beta> {
    BETA.iter().filter(move |b| b.z == z && b.a == a)
}

/// The strongest β branch pinned for the nuclide (z, a), if any.
pub fn beta_of(z: u32, a: u32) -> Option<&'static Beta> {
    branches_of(z, a).max_by(|x, y| x.branch().value().total_cmp(&y.branch().value()))
}

const fn measured(
    z: u32,
    a: u32,
    printed: &'static str,
    unit: Per,
    item: &'static str,
) -> Measured {
    Measured {
        z,
        a,
        printed,
        unit,
        item,
    }
}

/// The half-lives measured of the alpha emitters, as their items write them: the even-even
/// nuclei of the thorium, uranium and neptunium chains and their heavier kin, then two of odd A.
pub const HALF_LIVES: &[Measured] = &[
    measured(84, 212, "0.299", Per::Microsecond, "Q18888372"),
    measured(84, 214, "164.3", Per::Microsecond, "Q18888379"),
    measured(84, 216, "0.145", Per::Second, "Q18888381"),
    measured(84, 218, "3.098", Per::Minute, "Q18888391"),
    measured(86, 220, "55.6", Per::Second, "Q3280563"),
    measured(86, 222, "3.8235", Per::Day, "Q4387827"),
    measured(88, 224, "3.6319", Per::Day, "Q4387319"),
    measured(88, 226, "1600", Per::Year, "Q4387321"),
    measured(90, 228, "1.9116", Per::Year, "Q4819715"),
    measured(90, 230, "75400.0", Per::Year, "Q14755481"),
    measured(90, 232, "14000000000.0", Per::Year, "Q7885290"),
    measured(92, 234, "245500.0", Per::Year, "Q2153640"),
    measured(92, 236, "23420000.0", Per::Year, "Q5955496"),
    measured(92, 238, "4468000000", Per::Year, "Q1148503"),
    measured(94, 238, "87.7", Per::Year, "Q2663606"),
    measured(94, 240, "6561.0", Per::Year, "Q2330653"),
    measured(96, 244, "18.1", Per::Year, "Q3007678"),
    measured(84, 210, "138.376", Per::Day, "Q3395430"),
    measured(92, 235, "704000000", Per::Year, "Q848497"),
    measured(94, 239, "24110.0", Per::Year, "Q1141329"),
];

/// The measured half-life of the nuclide (z, a), if a pinned item gives one.
pub fn measured_half_life(z: u32, a: u32) -> Option<Q<Second>> {
    HALF_LIVES
        .iter()
        .find(|m| m.z == z && m.a == a)
        .map(Measured::half_life)
}

/// Fission fragments, as the section on fission prints their masses (digits not grouped).
pub const FRAGMENTS: &[Nuclide] = &[
    nu(36, 92, "Kr", "91.926269"),
    nu(38, 95, "Sr", "94.919388"),
    nu(38, 96, "Sr", "95.921750"),
    nu(54, 140, "Xe", "139.921610"),
    nu(56, 142, "Ba", "141.916361"),
];

const fn nu(z: u32, a: u32, symbol: &'static str, printed: &'static str) -> Nuclide {
    Nuclide {
        z,
        a,
        symbol,
        printed,
    }
}

/// Every nuclide of the table, in its order.
pub const NUCLIDES: &[Nuclide] = &[
    nu(0, 1, "n", "1.008 665"),
    nu(1, 1, "H", "1.007 825"),
    nu(1, 2, "H", "2.014 102"),
    nu(1, 3, "H", "3.016 050"),
    nu(2, 3, "He", "3.016 030"),
    nu(2, 4, "He", "4.002 603"),
    nu(3, 6, "Li", "6.015 121"),
    nu(3, 7, "Li", "7.016 003"),
    nu(4, 7, "Be", "7.016 928"),
    nu(4, 9, "Be", "9.012 182"),
    nu(5, 10, "B", "10.012 937"),
    nu(5, 11, "B", "11.009 305"),
    nu(6, 11, "C", "11.011 432"),
    nu(6, 12, "C", "12.000 000"),
    nu(6, 13, "C", "13.003 355"),
    nu(6, 14, "C", "14.003 241"),
    nu(7, 13, "N", "13.005 738"),
    nu(7, 14, "N", "14.003 074"),
    nu(7, 15, "N", "15.000 108"),
    nu(8, 15, "O", "15.003 065"),
    nu(8, 16, "O", "15.994 915"),
    nu(8, 18, "O", "17.999 160"),
    nu(9, 18, "F", "18.000 937"),
    nu(9, 19, "F", "18.998 403"),
    nu(10, 20, "Ne", "19.992 435"),
    nu(10, 22, "Ne", "21.991 383"),
    nu(11, 22, "Na", "21.994 434"),
    nu(11, 23, "Na", "22.989 767"),
    nu(11, 24, "Na", "23.990 961"),
    nu(12, 24, "Mg", "23.985 042"),
    nu(13, 27, "Al", "26.981 539"),
    nu(14, 28, "Si", "27.976 927"),
    nu(14, 31, "Si", "30.975 362"),
    nu(15, 31, "P", "30.973 762"),
    nu(15, 32, "P", "31.973 907"),
    nu(16, 32, "S", "31.972 070"),
    nu(16, 35, "S", "34.969 031"),
    nu(17, 35, "Cl", "34.968 852"),
    nu(17, 37, "Cl", "36.965 903"),
    nu(18, 40, "Ar", "39.962 384"),
    nu(19, 39, "K", "38.963 707"),
    nu(19, 40, "K", "39.963 999"),
    nu(20, 40, "Ca", "39.962 591"),
    nu(21, 45, "Sc", "44.955 910"),
    nu(22, 48, "Ti", "47.947 947"),
    nu(23, 51, "V", "50.943 962"),
    nu(24, 52, "Cr", "51.940 509"),
    nu(25, 55, "Mn", "54.938 047"),
    nu(26, 56, "Fe", "55.934 939"),
    nu(27, 59, "Co", "58.933 198"),
    nu(27, 60, "Co", "59.933 819"),
    nu(28, 58, "Ni", "57.935 346"),
    nu(28, 60, "Ni", "59.930 788"),
    nu(29, 63, "Cu", "62.939 598"),
    nu(29, 65, "Cu", "64.927 793"),
    nu(30, 64, "Zn", "63.929 145"),
    nu(30, 66, "Zn", "65.926 034"),
    nu(31, 69, "Ga", "68.925 580"),
    nu(32, 72, "Ge", "71.922 079"),
    nu(32, 74, "Ge", "73.921 177"),
    nu(33, 75, "As", "74.921 594"),
    nu(34, 80, "Se", "79.916 520"),
    nu(35, 79, "Br", "78.918 336"),
    nu(36, 84, "Kr", "83.911 507"),
    nu(37, 85, "Rb", "84.911 794"),
    nu(38, 86, "Sr", "85.909 267"),
    nu(38, 88, "Sr", "87.905 619"),
    nu(38, 90, "Sr", "89.907 738"),
    nu(39, 89, "Y", "88.905 849"),
    nu(39, 90, "Y", "89.907 152"),
    nu(40, 90, "Zr", "89.904 703"),
    nu(41, 93, "Nb", "92.906 377"),
    nu(42, 98, "Mo", "97.905 406"),
    nu(43, 98, "Tc", "97.907 215"),
    nu(44, 102, "Ru", "101.904 348"),
    nu(45, 103, "Rh", "102.905 500"),
    nu(46, 106, "Pd", "105.903 478"),
    nu(47, 107, "Ag", "106.905 092"),
    nu(47, 109, "Ag", "108.904 757"),
    nu(48, 114, "Cd", "113.903 357"),
    nu(49, 115, "In", "114.903 880"),
    nu(50, 120, "Sn", "119.902 200"),
    nu(51, 121, "Sb", "120.903 821"),
    nu(52, 130, "Te", "129.906 229"),
    nu(53, 127, "I", "126.904 473"),
    nu(53, 131, "I", "130.906 114"),
    nu(54, 132, "Xe", "131.904 144"),
    nu(54, 136, "Xe", "135.907 214"),
    nu(55, 133, "Cs", "132.905 429"),
    nu(55, 134, "Cs", "133.906 696"),
    nu(56, 137, "Ba", "136.905 812"),
    nu(56, 138, "Ba", "137.905 232"),
    nu(57, 139, "La", "138.906 346"),
    nu(58, 140, "Ce", "139.905 433"),
    nu(59, 141, "Pr", "140.907 647"),
    nu(60, 142, "Nd", "141.907 719"),
    nu(61, 145, "Pm", "144.912 743"),
    nu(62, 152, "Sm", "151.919 729"),
    nu(63, 153, "Eu", "152.921 225"),
    nu(64, 158, "Gd", "157.924 099"),
    nu(65, 159, "Tb", "158.925 342"),
    nu(66, 164, "Dy", "163.929 171"),
    nu(67, 165, "Ho", "164.930 319"),
    nu(68, 166, "Er", "165.930 290"),
    nu(69, 169, "Tm", "168.934 212"),
    nu(70, 174, "Yb", "173.938 859"),
    nu(71, 175, "Lu", "174.940 770"),
    nu(72, 180, "Hf", "179.946 545"),
    nu(73, 181, "Ta", "180.947 992"),
    nu(74, 184, "W", "183.950 928"),
    nu(75, 187, "Re", "186.955 744"),
    nu(76, 191, "Os", "190.960 920"),
    nu(76, 192, "Os", "191.961 467"),
    nu(77, 191, "Ir", "190.960 584"),
    nu(77, 193, "Ir", "192.962 917"),
    nu(78, 195, "Pt", "194.964 766"),
    nu(79, 197, "Au", "196.966 543"),
    nu(79, 198, "Au", "197.968 217"),
    nu(80, 199, "Hg", "198.968 253"),
    nu(80, 202, "Hg", "201.970 617"),
    nu(81, 205, "Tl", "204.974 401"),
    nu(82, 206, "Pb", "205.974 440"),
    nu(82, 207, "Pb", "206.975 872"),
    nu(82, 208, "Pb", "207.976 627"),
    nu(82, 210, "Pb", "209.984 163"),
    nu(82, 211, "Pb", "210.988 735"),
    nu(82, 212, "Pb", "211.991 871"),
    nu(83, 209, "Bi", "208.980 374"),
    nu(83, 211, "Bi", "210.987 255"),
    nu(84, 210, "Po", "209.982 848"),
    nu(85, 218, "At", "218.008 684"),
    nu(86, 222, "Rn", "222.017 570"),
    nu(87, 223, "Fr", "223.019 733"),
    nu(88, 226, "Ra", "226.025 402"),
    nu(89, 227, "Ac", "227.027 750"),
    nu(90, 228, "Th", "228.028 715"),
    nu(90, 232, "Th", "232.038 054"),
    nu(91, 231, "Pa", "231.035 880"),
    nu(92, 233, "U", "233.039 628"),
    nu(92, 235, "U", "235.043 924"),
    nu(92, 236, "U", "236.045 562"),
    nu(92, 238, "U", "238.050 784"),
    nu(92, 239, "U", "239.054 289"),
    nu(93, 239, "Np", "239.052 933"),
    nu(94, 239, "Pu", "239.052 157"),
    nu(95, 243, "Am", "243.061 375"),
    nu(96, 245, "Cm", "245.065 483"),
    nu(97, 247, "Bk", "247.070 300"),
    nu(98, 249, "Cf", "249.074 844"),
    nu(99, 254, "Es", "254.088 019"),
    nu(100, 253, "Fm", "253.085 173"),
    nu(101, 255, "Md", "255.091 081"),
    nu(102, 255, "No", "255.093 260"),
    nu(103, 257, "Lr", "257.099 480"),
    nu(104, 261, "Rf", "261.108 690"),
    nu(105, 262, "Db", "262.113 760"),
    nu(106, 263, "Sg", "263.11 86"),
    nu(107, 262, "Bh", "262.123 1"),
    nu(108, 264, "Hs", "264.128 5"),
    nu(109, 266, "Mt", "266.137 8"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mass_is_the_pinned_tables() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/openstax/college-physics-2e/m42699.cnxml"
        );
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        for n in NUCLIDES {
            assert!(
                text.contains(n.printed),
                "{}-{}: {}",
                n.symbol,
                n.a,
                n.printed
            );
            assert!(n.mass().value().is_finite(), "{}-{}", n.symbol, n.a);
            // A nucleus is its nucleons, a mass number from the nearest whole number of u.
            assert!(
                (n.mass().value() - f64::from(n.a)).abs() < 0.5,
                "{}-{}",
                n.symbol,
                n.a
            );
        }
        assert_eq!(NUCLIDES.len(), 160);
    }

    #[test]
    fn every_abundance_is_printed_in_its_nuclides_row() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/openstax/college-physics-2e/m42699.cnxml"
        );
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let rows: Vec<&str> = text.split("<row>").collect();
        for (z, a, p) in ABUNDANCES {
            let n = nuclide(*z, *a).unwrap_or_else(|| panic!("{z}-{a}"));
            let row = rows.iter().find(|r| r.contains(n.printed));
            let row = row.unwrap_or_else(|| panic!("{z}-{a}: no row"));
            assert!(row.contains(&format!(">{p}%<")), "{z}-{a}: {p}");
        }
        // Each element's isotopes listed add to a whole, within what the appendix leaves out
        // (oxygen-17's 0.04 %): every element of the table, so none averages below its
        // lightest isotope.
        for (z, ..) in ABUNDANCES {
            let sum: f64 = ABUNDANCES
                .iter()
                .filter(|r| r.0 == *z)
                .filter_map(|r| abundance(r.0, r.1))
                .map(|q| q.value())
                .sum();
            assert!((sum - 100.).abs() <= 0.05, "{z}: {sum}");
        }
    }

    #[test]
    fn every_fragment_is_the_pinned_sections_and_not_in_the_table() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/openstax/university-physics-volume-3/m58611.cnxml"
        );
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        for n in FRAGMENTS {
            assert!(text.contains(n.printed), "{}-{}", n.symbol, n.a);
            assert!(
                (n.mass().value() - f64::from(n.a)).abs() < 0.5,
                "{}-{}",
                n.symbol,
                n.a
            );
            assert!(!NUCLIDES.iter().any(|m| m.z == n.z && m.a == n.a));
            assert_eq!(nuclide(n.z, n.a), Some(*n));
        }
    }

    /// Whether the pinned item states `property` (in its first statement when `first`, the one
    /// a reader sees; else in any) with its value's amount as written and its unit's item.
    fn states(item: &str, property: &str, amount: &str, unit: &str, first: bool) -> bool {
        let path = format!(
            "{}/../../corpus/wikidata/{item}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let want =
            format!("\"amount\":\"+{amount}\",\"unit\":\"http://www.wikidata.org/entity/{unit}\"");
        // Each statement's value follows its property's name in its main snak.
        let snak = format!("\"mainsnak\":{{\"snaktype\":\"value\",\"property\":\"{property}\"");
        let mut values = text
            .split(&snak)
            .skip(1)
            .map(|s| s.split("\"type\":\"quantity\"").next().unwrap_or_default());
        if first {
            values.next().is_some_and(|v| v.contains(&want))
        } else {
            values.any(|v| v.contains(&want))
        }
    }

    #[test]
    fn every_items_mass_and_half_life_is_its_pinned_statement() {
        for (n, item) in ITEMS {
            // In daltons (Q483261), as the item writes it.
            assert!(
                states(item, "P2067", n.printed, "Q483261", false),
                "{}-{}",
                n.symbol,
                n.a
            );
            assert!((n.mass().value() - f64::from(n.a)).abs() < 0.5);
            assert!(
                !NUCLIDES
                    .iter()
                    .chain(FRAGMENTS)
                    .any(|m| m.z == n.z && m.a == n.a)
            );
        }
        for m in HALF_LIVES {
            let unit = match m.unit {
                Per::Microsecond => "Q842015",
                Per::Second => "Q11574",
                Per::Minute => "Q7727",
                Per::Hour => "Q25235",
                Per::Day => "Q573",
                Per::Year => "Q1092296",
            };
            assert!(
                states(m.item, "P2114", m.printed, unit, true),
                "{}-{}",
                m.z,
                m.a
            );
            assert!(nuclide(m.z, m.a).is_some(), "{}-{}", m.z, m.a);
            assert!(nuclide(m.z - 2, m.a - 4).is_some(), "{}-{}", m.z, m.a);
        }
        // Polonium-212 lives 0.299 µs; thorium-232, 14 billion years.
        let po = measured_half_life(84, 212).map_or(0., |t| t.value());
        let th = measured_half_life(90, 232).map_or(0., |t| t.value());
        assert!(
            (po - 2.99e-7).abs() < 1e-12 && (th / 4.418e17 - 1.).abs() < 1e-3,
            "{po} {th}"
        );
    }

    /// ENSDF's records of a pinned dataset, by its 80 columns: (record type, the line).
    fn records(file: &str) -> Vec<(char, String)> {
        let path = format!(
            "{}/../../corpus/nndc/{file}.html",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let body = text.split("<pre>").nth(1).unwrap_or_default();
        let body = body.split("</pre>").next().unwrap_or_default();
        body.lines()
            .filter(|l| l.len() > 9 && l.get(5..7) == Some("  "))
            .filter_map(|l| Some((l.chars().nth(7)?, l.to_string())))
            .collect()
    }

    fn field(line: &str, from: usize, to: usize) -> &str {
        line.get(from..to.min(line.len()))
            .unwrap_or_default()
            .trim()
    }

    #[test]
    fn every_log_ft_is_its_pinned_ensdf_dataset() {
        let unit = |u: Per| match u {
            Per::Microsecond => "US",
            Per::Second => "S",
            Per::Minute => "M",
            Per::Hour => "H",
            Per::Day => "D",
            Per::Year => "Y",
        };
        let kev = |s: &str| s.parse::<f64>().unwrap_or(f64::NAN);
        for b in BETA {
            let rec = records(b.file);
            let p = rec.iter().find(|(t, _)| *t == 'P').map(|(_, l)| l.as_str());
            let p = p.unwrap_or_else(|| panic!("{}: no parent record", b.file));
            assert_eq!(kev(field(p, 9, 19)), kev(b.parent_level), "{}", b.file);
            let t = format!("{} {}", b.half_life, unit(b.unit));
            assert_eq!(field(p, 39, 49), t, "{}", b.file);
            // The level, then its β record (B for β−, E for β+ and capture) before the next level.
            let at = rec
                .iter()
                .position(|(t, l)| *t == 'L' && kev(field(l, 9, 19)) == kev(b.level));
            let at = at.unwrap_or_else(|| panic!("{}: no level {}", b.file, b.level));
            let kind = if b.emits == Emits::Electron { 'B' } else { 'E' };
            let fed = rec[at + 1..].iter().take_while(|(t, _)| *t != 'L');
            let fed = fed
                .filter(|(t, _)| *t == kind)
                .map(|(_, l)| l.as_str())
                .next();
            let fed = fed.unwrap_or_else(|| panic!("{}: no {kind} record", b.file));
            assert_eq!(field(fed, 21, 29), b.branch, "{}", b.file);
            assert_eq!(field(fed, 41, 49), b.log_ft, "{}", b.file);
            assert_eq!(field(fed, 77, 79), b.unique, "{}", b.file);
            assert!(nuclide(b.z, b.a).is_some(), "{}", b.file);
            let dz = if b.emits == Emits::Electron {
                b.z + 1
            } else {
                b.z - 1
            };
            assert!(nuclide(dz, b.a).is_some(), "{}", b.file);
        }
        // Carbon-14: 5700 years, log ft 9.040; the superallowed ft near 3000 s.
        let c = beta_of(6, 14).map(|b| (b.half_life().value(), b.ft().value()));
        let (t, ft) = c.unwrap_or_default();
        assert!(
            (t / 1.799e11 - 1.).abs() < 1e-3 && (ft / 1.0965e9 - 1.).abs() < 1e-3,
            "{t} {ft}"
        );
        for (z, a) in [(8, 14), (6, 10), (13, 26)] {
            let ft = beta_of(z, a).map_or(0., |b| b.ft().value());
            assert!((2900. ..3200.).contains(&ft), "{z} {a}: {ft}");
        }
    }

    #[test]
    fn helium_4_weighs_less_than_its_parts() {
        // Two hydrogen atoms and two neutrons outweigh a helium-4 atom: its binding.
        let (h, n, he) = (nuclide(1, 1), nuclide(0, 1), nuclide(2, 4));
        let (Some(h), Some(n), Some(he)) = (h, n, he) else {
            panic!("missing");
        };
        let defect = 2. * h.mass().value() + 2. * n.mass().value() - he.mass().value();
        assert!((defect - 0.030_377).abs() < 1e-6, "{defect}");
    }

    /// Every β row's numbers are numbers: a row the table could not read is a failure here,
    /// never a NaN in a row on the screen.
    #[test]
    fn every_beta_row_reads_as_finite_numbers() {
        for b in BETA {
            let all = [
                b.half_life().value(),
                b.level().value(),
                b.parent_level().value(),
                b.branch().value(),
                b.ft().value(),
            ];
            assert!(all.iter().all(|x| x.is_finite()), "{}: {all:?}", b.file);
        }
    }
}
