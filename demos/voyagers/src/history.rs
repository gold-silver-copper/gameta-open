//! The voyages before the logbooks, as published reconstructions give
//! them: where the first people of each island group came from and about
//! when (radiocarbon), and the waypoints of Magellan-Elcano's and Cook's
//! voyages from their journals. The legs between the waypoints are drawn
//! as great circles: the real tracks wandered.

/// An island group's first settlement: its name, where, about when
/// (decimal year, negative BC), and the group the voyagers came from
/// (an index into [`SETTLEMENTS`], or none for the start).
pub struct Settlement {
    pub name: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub year: f64,
    pub from: Option<usize>,
}

/// The settlement of Remote Oceania, from the radiocarbon reconstructions:
/// Lapita in the Bismarcks about 3,300 years ago (Denham, Bronk Ramsey and
/// Specht 2012, Antiquity), Vanuatu about 3,000 (Petchey et al. 2014),
/// Tonga 2,838 (Burley, Weisler and Zhao 2012, PLoS ONE), Samoa about
/// 2,750 (Petchey 2001); then, after a long pause, East Polynesia in two
/// pulses, the Society Islands about AD 1025-1120 and the remote islands
/// AD 1190-1290 (Wilmshurst et al. 2011, PNAS 108:1815), New Zealand about
/// AD 1250-1280 (Wilmshurst et al. 2008, PNAS 105:7676), the Chathams
/// about AD 1450.
pub const SETTLEMENTS: [Settlement; 15] = [
    Settlement {
        name: "BISMARCKS",
        lat: -3.0,
        lon: 151.0,
        year: -1349.0,
        from: None,
    },
    Settlement {
        name: "SOLOMONS",
        lat: -10.5,
        lon: 165.8,
        year: -1150.0,
        from: Some(0),
    },
    Settlement {
        name: "VANUATU",
        lat: -17.75,
        lon: 168.3,
        year: -1000.0,
        from: Some(1),
    },
    Settlement {
        name: "NEW CALEDONIA",
        lat: -21.5,
        lon: 165.5,
        year: -1000.0,
        from: Some(2),
    },
    Settlement {
        name: "FIJI",
        lat: -18.0,
        lon: 177.6,
        year: -950.0,
        from: Some(2),
    },
    Settlement {
        name: "TONGA",
        lat: -21.1,
        lon: -175.2,
        year: -887.0,
        from: Some(4),
    },
    Settlement {
        name: "SAMOA",
        lat: -13.85,
        lon: -171.9,
        year: -800.0,
        from: Some(5),
    },
    Settlement {
        name: "SOCIETY ISLANDS",
        lat: -17.6,
        lon: -149.4,
        year: 1025.0,
        from: Some(6),
    },
    Settlement {
        name: "COOK ISLANDS",
        lat: -21.2,
        lon: -159.8,
        year: 1190.0,
        from: Some(7),
    },
    Settlement {
        name: "MARQUESAS",
        lat: -8.9,
        lon: -140.1,
        year: 1190.0,
        from: Some(7),
    },
    Settlement {
        name: "MANGAREVA",
        lat: -23.1,
        lon: -134.95,
        year: 1190.0,
        from: Some(7),
    },
    Settlement {
        name: "HAWAI'I",
        lat: 20.8,
        lon: -156.3,
        year: 1219.0,
        from: Some(9),
    },
    Settlement {
        name: "RAPA NUI",
        lat: -27.1,
        lon: -109.35,
        year: 1200.0,
        from: Some(10),
    },
    Settlement {
        name: "AOTEAROA",
        lat: -41.5,
        lon: 174.05,
        year: 1250.0,
        from: Some(8),
    },
    Settlement {
        name: "CHATHAMS",
        lat: -44.0,
        lon: -176.5,
        year: 1450.0,
        from: Some(13),
    },
];

/// A waypoint: the date (y, m, d), latitude and longitude, and what
/// happened there (shown as it is reached), if anything.
pub type Waypoint = ((i64, i64, i64), f64, f64, &'static str);

/// Magellan and Elcano, 1519-1522, from Antonio Pigafetta's account: the
/// fleet of five ships and about 270 men leaving Sanlucar, the Victoria
/// and 18 men coming home.
pub const MAGELLAN: [Waypoint; 26] = [
    (
        (1519, 9, 20),
        36.78,
        -6.35,
        "SANLUCAR: FIVE SHIPS, ABOUT 270 MEN",
    ),
    ((1519, 9, 26), 28.3, -16.5, "TENERIFE"),
    ((1519, 10, 20), 8.0, -15.0, "BECALMED OFF SIERRA LEONE"),
    ((1519, 11, 29), -8.3, -34.9, "BRAZIL"),
    ((1519, 12, 13), -22.9, -43.2, "RIO DE JANEIRO"),
    ((1520, 1, 10), -34.9, -56.0, "RIO DE LA PLATA"),
    (
        (1520, 3, 31),
        -49.3,
        -67.7,
        "PUERTO SAN JULIAN: WINTER, MUTINY",
    ),
    ((1520, 8, 24), -49.3, -67.7, ""),
    ((1520, 10, 21), -52.3, -68.4, "THE STRAIT"),
    ((1520, 11, 28), -52.7, -74.7, "THE PACIFIC"),
    ((1520, 12, 18), -32.3, -80.0, ""),
    ((1521, 1, 24), -14.8, -138.8, "SAN PABLO"),
    ((1521, 2, 4), -11.4, -151.8, "TIBURONES"),
    (
        (1521, 3, 6),
        13.4,
        144.7,
        "GUAM: 98 DAYS WITHOUT FRESH FOOD",
    ),
    ((1521, 3, 16), 10.73, 125.72, "THE PHILIPPINES"),
    ((1521, 4, 7), 10.3, 123.9, "CEBU"),
    ((1521, 4, 27), 10.3, 124.0, "MACTAN: MAGELLAN KILLED"),
    ((1521, 7, 8), 4.9, 114.9, "BRUNEI"),
    ((1521, 11, 8), 0.68, 127.4, "TIDORE: THE SPICE ISLANDS"),
    ((1521, 12, 21), 0.68, 127.4, "ELCANO TAKES THE VICTORIA ON"),
    ((1522, 1, 26), -9.2, 124.9, "TIMOR"),
    ((1522, 3, 18), -37.8, 77.5, "AMSTERDAM ISLAND"),
    ((1522, 5, 19), -34.6, 18.5, "CAPE OF GOOD HOPE"),
    ((1522, 7, 9), 14.9, -23.5, "CAPE VERDE"),
    ((1522, 9, 6), 36.78, -6.35, "SANLUCAR: ONE SHIP, 18 MEN"),
    ((1522, 9, 8), 37.39, -5.99, "SEVILLE"),
];

/// James Cook's three voyages, 1768-1780, from his journals (the third
/// goes on under Clerke and Gore after Cook's death).
pub const COOK: [&[Waypoint]; 3] = [
    &[
        ((1768, 8, 26), 50.37, -4.14, "PLYMOUTH: ENDEAVOUR"),
        ((1768, 9, 13), 32.65, -16.9, ""),
        ((1768, 11, 13), -22.9, -43.2, ""),
        ((1769, 1, 15), -54.8, -65.2, ""),
        ((1769, 1, 25), -56.3, -67.3, "CAPE HORN"),
        ((1769, 4, 13), -17.5, -149.5, "TAHITI: THE TRANSIT OF VENUS"),
        ((1769, 10, 7), -38.7, 178.1, "NEW ZEALAND"),
        ((1769, 11, 15), -36.8, 175.9, ""),
        ((1770, 1, 15), -41.1, 174.4, ""),
        ((1770, 3, 10), -47.3, 167.4, ""),
        ((1770, 3, 31), -40.5, 172.6, ""),
        ((1770, 4, 29), -34.0, 151.2, "BOTANY BAY"),
        ((1770, 6, 11), -15.8, 145.6, "AGROUND ON THE REEF"),
        ((1770, 8, 22), -10.7, 142.4, ""),
        ((1770, 10, 10), -6.1, 106.8, "BATAVIA"),
        ((1771, 3, 15), -33.9, 18.4, ""),
        ((1771, 5, 1), -15.95, -5.7, ""),
        ((1771, 7, 12), 51.2, 1.4, "HOME"),
    ],
    &[
        ((1772, 7, 13), 50.37, -4.14, "PLYMOUTH: RESOLUTION"),
        ((1772, 10, 30), -33.9, 18.4, ""),
        (
            (1773, 1, 17),
            -66.6,
            39.6,
            "FIRST ACROSS THE ANTARCTIC CIRCLE",
        ),
        ((1773, 2, 8), -61.0, 95.0, ""),
        ((1773, 3, 26), -45.7, 166.6, ""),
        ((1773, 8, 17), -17.5, -149.5, ""),
        ((1773, 10, 2), -21.1, -175.2, ""),
        ((1773, 11, 3), -41.1, 174.4, ""),
        ((1773, 12, 20), -66.5, -178.0, ""),
        ((1774, 1, 30), -71.17, -106.9, "71 10 S: FARTHEST SOUTH"),
        ((1774, 3, 11), -27.1, -109.4, "RAPA NUI"),
        ((1774, 4, 7), -9.8, -139.0, ""),
        ((1774, 4, 22), -17.5, -149.5, ""),
        ((1774, 7, 17), -16.2, 167.5, ""),
        ((1774, 9, 4), -20.5, 164.8, "NEW CALEDONIA"),
        ((1774, 10, 18), -41.1, 174.4, ""),
        ((1774, 12, 29), -56.3, -67.3, ""),
        ((1775, 1, 17), -54.3, -36.5, "SOUTH GEORGIA"),
        ((1775, 3, 22), -33.9, 18.4, ""),
        ((1775, 7, 30), 50.75, -1.1, "HOME"),
    ],
    &[
        (
            (1776, 7, 12),
            50.37,
            -4.14,
            "PLYMOUTH: RESOLUTION AND DISCOVERY",
        ),
        ((1776, 10, 18), -33.9, 18.4, ""),
        ((1776, 12, 24), -49.3, 69.5, ""),
        ((1777, 1, 26), -43.35, 147.3, ""),
        ((1777, 2, 12), -41.1, 174.4, ""),
        ((1777, 5, 1), -19.8, -174.4, ""),
        ((1777, 8, 13), -17.5, -149.5, ""),
        ((1778, 1, 18), 21.95, -159.7, "KAUA'I"),
        ((1778, 3, 29), 49.6, -126.6, "NOOTKA SOUND"),
        ((1778, 5, 12), 60.5, -146.5, ""),
        ((1778, 8, 9), 65.6, -168.1, "BERING STRAIT"),
        ((1778, 8, 18), 70.73, -162.0, "ICY CAPE: THE ICE"),
        ((1778, 10, 3), 53.9, -166.5, ""),
        ((1778, 11, 26), 20.8, -156.3, ""),
        ((1779, 1, 17), 19.48, -155.93, "KEALAKEKUA BAY"),
        ((1779, 2, 14), 19.48, -155.93, "COOK KILLED"),
        ((1779, 4, 29), 53.0, 158.65, ""),
        ((1779, 12, 4), 22.2, 113.5, ""),
        ((1780, 4, 12), -33.9, 18.4, ""),
        ((1780, 8, 22), 58.96, -3.3, ""),
        ((1780, 10, 4), 51.5, 0.6, "HOME"),
    ],
];
