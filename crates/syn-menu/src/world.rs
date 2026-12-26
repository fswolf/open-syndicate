//! The world map's tables, copied from MAIN.EXE's image.

use syn_engine::language::Phrase;
use syn_engine::phrase;

/// One of the 50 records of 19 bytes at 0x5B060 (its eight neighbours, +9,
/// are `syn_engine::calendar::NEIGHBOURS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// +0, +2: where its picture of 128 x 88 is on the map.
    pub at: (u16, u16),
    /// +4, +6: from there to the point its line ends at.
    pub point: (u16, u16),
    /// +8: which of the `BOXES` the owner's sign is shown in.
    pub sign: u8,
    /// +0x11: its mission.
    pub mission: u8,
    /// +0x12: its name, a line of `NAMES`.
    pub name: u8,
}

#[rustfmt::skip]
pub const PLACES: [Place; 50] = [
    Place { at: (46, 18), point: (28, 18), sign: 0, mission: 17, name: 28 },
    Place { at: (90, 16), point: (14, 24), sign: 0, mission: 39, name: 29 },
    Place { at: (122, 6), point: (60, 28), sign: 10, mission: 8, name: 26 },
    Place { at: (218, 16), point: (32, 22), sign: 10, mission: 16, name: 25 },
    Place { at: (320, 22), point: (24, 38), sign: 12, mission: 20, name: 12 },
    Place { at: (370, 20), point: (32, 40), sign: 13, mission: 18, name: 23 },
    Place { at: (434, 10), point: (22, 36), sign: 13, mission: 22, name: 22 },
    Place { at: (482, 30), point: (44, 22), sign: 20, mission: 12, name: 31 },
    Place { at: (70, 36), point: (28, 26), sign: 1, mission: 21, name: 27 },
    Place { at: (290, 70), point: (24, 26), sign: 11, mission: 1, name: 11 },
    Place { at: (334, 54), point: (24, 32), sign: 12, mission: 15, name: 13 },
    Place { at: (372, 58), point: (32, 30), sign: 13, mission: 10, name: 14 },
    Place { at: (436, 74), point: (14, 26), sign: 13, mission: 9, name: 21 },
    Place { at: (434, 62), point: (52, 18), sign: 20, mission: 3, name: 24 },
    Place { at: (532, 76), point: (8, 16), sign: 20, mission: 2, name: 20 },
    Place { at: (160, 52), point: (16, 16), sign: 10, mission: 42, name: 30 },
    Place { at: (56, 76), point: (16, 14), sign: 1, mission: 5, name: 44 },
    Place { at: (76, 76), point: (18, 16), sign: 1, mission: 23, name: 48 },
    Place { at: (110, 76), point: (6, 14), sign: 6, mission: 34, name: 47 },
    Place { at: (140, 76), point: (16, 14), sign: 6, mission: 29, name: 46 },
    Place { at: (278, 124), point: (20, 10), sign: 11, mission: 28, name: 0 },
    Place { at: (288, 124), point: (36, 28), sign: 11, mission: 35, name: 1 },
    Place { at: (344, 116), point: (40, 20), sign: 14, mission: 6, name: 4 },
    Place { at: (398, 106), point: (28, 22), sign: 14, mission: 4, name: 15 },
    Place { at: (474, 98), point: (36, 20), sign: 19, mission: 50, name: 19 },
    Place { at: (56, 98), point: (28, 14), sign: 2, mission: 32, name: 45 },
    Place { at: (100, 106), point: (6, 10), sign: 6, mission: 24, name: 43 },
    Place { at: (198, 130), point: (8, 6), sign: 7, mission: 37, name: 49 },
    Place { at: (266, 140), point: (16, 22), sign: 7, mission: 41, name: 2 },
    Place { at: (336, 156), point: (20, 10), sign: 8, mission: 33, name: 6 },
    Place { at: (378, 146), point: (22, 12), sign: 14, mission: 38, name: 5 },
    Place { at: (440, 118), point: (26, 24), sign: 14, mission: 7, name: 16 },
    Place { at: (492, 136), point: (16, 10), sign: 19, mission: 48, name: 17 },
    Place { at: (66, 122), point: (12, 12), sign: 2, mission: 26, name: 42 },
    Place { at: (120, 172), point: (16, 16), sign: 3, mission: 44, name: 35 },
    Place { at: (280, 170), point: (30, 10), sign: 8, mission: 45, name: 3 },
    Place { at: (326, 166), point: (24, 38), sign: 9, mission: 27, name: 7 },
    Place { at: (370, 172), point: (14, 30), sign: 14, mission: 40, name: 8 },
    Place { at: (118, 206), point: (12, 10), sign: 4, mission: 14, name: 36 },
    Place { at: (142, 184), point: (16, 26), sign: 7, mission: 36, name: 41 },
    Place { at: (180, 196), point: (14, 26), sign: 8, mission: 46, name: 40 },
    Place { at: (328, 226), point: (12, 22), sign: 9, mission: 31, name: 10 },
    Place { at: (354, 212), point: (8, 30), sign: 15, mission: 13, name: 9 },
    Place { at: (502, 250), point: (18, 34), sign: 17, mission: 11, name: 32 },
    Place { at: (542, 246), point: (26, 24), sign: 18, mission: 19, name: 33 },
    Place { at: (542, 282), point: (24, 10), sign: 18, mission: 43, name: 34 },
    Place { at: (152, 230), point: (20, 12), sign: 5, mission: 49, name: 39 },
    Place { at: (148, 242), point: (10, 38), sign: 5, mission: 30, name: 37 },
    Place { at: (170, 252), point: (8, 16), sign: 5, mission: 47, name: 38 },
    Place { at: (504, 160), point: (36, 44), sign: 16, mission: 25, name: 18 },
];

/// 0x5B416: where the signs are shown, in the page's own 320 x 200.
#[rustfmt::skip]
pub const BOXES: [(u16, u16); 21] = [
    (7, 6), (7, 30), (7, 64), (31, 90), (45, 129), (108, 133), (75, 62), (104, 83), (122, 105), (143, 126), (113, 39), (122, 47), (145, 12), (177, 6), (211, 93), (207, 125), (236, 99), (230, 127), (299, 130), (283, 67), (293, 35),
];

/// 0x5B46A: a player's colour on the map, by the number at +0xF of its
/// record (which a new game makes the player's own number).
pub const COLOURS: [u8; 8] = [0x6, 0x7, 0xe, 0x3, 0xb, 0xc, 0xd, 0xf];

/// 0x541A4: the territories' names, in the three languages.
#[rustfmt::skip]
pub const NAMES: [Phrase; 50] = [
    phrase!["ALGERIA", "ALGERIE", "ALGERIA", "ALGERIEN", "ARGELIA"],
    phrase!["LYBIA", "LYBIE", "LIBIA", "LIBYEN", "LIBIA"],
    phrase!["MAURITANIA", "MAURITANIE", "MAURITANIA", "MAURETANIEN", "MAURITANIA"],
    phrase!["NIGERIA", "NIGERIA", "NIGERIA", "NIGERIA", "NIGERIA"],
    phrase!["IRAQ", "IRAQ", "IRAQ", "IRAK", "IRAK"],
    phrase!["ARABIA", "ARABIE", "ARABIA", "ARABIEN", "ARABIA"],
    phrase!["SUDAN", "SOUDAN", "SUDAN", "SUDAN", "SUDAN"],
    phrase!["ZAIRE", "ZAIRE", "ZAIRE", "ZAIRE", "ZAIRE"],
    phrase!["KENYA", "KENYA", "KENIA", "KENIA", "KENIA"],
    phrase!["MOZAMBIQUE", "MOZAMBIQUE", "MOZAMBICO", "MOSAMBIK", "MOZAMBIQUE"],
    phrase!["SOUTH AFRICA", "AFRIQUE DU SUD", "SUD AFRICA", "SÜDAFRIKA", "SUDAFRICA"],
    phrase!["WESTERN EUROPE", "EUROPE DE L'OUEST", "EUROPA OCCIDENTALE", "WESTEUROPA", "EUROPA OCCIDENTAL"],
    phrase!["SCANDINAVIA", "SCANDINAVIE", "SCANDINAVIA", "SKANDINAVIEN", "ESCANDINAVIA"],
    phrase!["CENTRAL EUROPE", "EUROPE CENTRALE", "EUROPA CENTRALE", "MITTELEUROPA", "EUROPA CENTRAL"],
    phrase!["EASTERN EUROPE", "EUROPE DE L'EST", "EUROPA ORIENTALE", "OSTEUROPA", "EUROPA ORIENTAL"],
    phrase!["IRAN", "IRAN", "IRAN", "IRAN", "IRAN"],
    phrase!["INDIA", "INDE", "INDIA", "INDIEN", "INDIA"],
    phrase!["PACIFIC RIM", "CEINTURE DU PACIFIQUE", "BACINO PACIFICO", "PAZIFIKA", "BORDE PACIFICO"],
    phrase!["INDONESIA", "INDONESIE", "INDONESIA", "INDONESIEN", "INDONESIA"],
    phrase!["CHINA", "CHINE", "CINA", "CHINA", "CHINA"],
    phrase!["FAR EAST", "EXTREME-ORIENT", "ESTREMO ORIENTE", "FERNER OSTEN", "EXTREMO ORIENTE"],
    phrase!["KAZAKHSTAN", "KAZAKHSTAN", "KAZAKHISTAN", "KASACHSTAN", "KAZAKHISTAN"],
    phrase!["SIBERIA", "SIBERIE", "SIBERIA", "SIBIRIEN", "SIBERIA"],
    phrase!["URALS", "OURAL", "URALI", "URAL", "URALES"],
    phrase!["MONGOLIA", "MONGOLIE", "MONGOLIA", "MONGOLEI", "MONGOLIA"],
    phrase!["GREENLAND", "GROENLAND", "GROENLANDIA", "GRÖNLAND", "GROENLANDIA"],
    phrase!["NORTHEAST TERRITORIES", "TERRITOIRES DU NORD-EST", "TERRITORI NORD-ORIENTALI", "NORDOST-TERRITORIEN", "TERRITORIOS DEL NORDESTE"],
    phrase!["YUKON", "YUKON", "YUKON", "YUKON", "YUKON"],
    phrase!["ALASKA", "ALASKA", "ALASKA", "ALASKA", "ALASKA"],
    phrase!["NORTHWEST TERRITORIES", "TERRITOIRES DU NORD-OUEST", "TERRITORI NORD-OCCIDENTALI", "NORDWEST-TERRITORIEN", "TERRITORIOS DEL NOROESTE"],
    phrase!["NEWFOUNDLAND", "TERRE-NEUVE", "TERRANOVA", "NEUFUNDLAND", "TERRANOVA"],
    phrase!["KAMCHATKA", "KAMCHATKA", "KAMCHATKA", "KAMTSCHATKA", "KAMCHATKA"],
    phrase!["WESTERN AUSTRALIA", "AUSTRALIE OCCIDENTALE", "AUSTRALIA ORIENTALE", "WEST-AUSTRALIEN", "AUSTRALIA OCCIDENTAL"],
    phrase!["NORTHERN TERRITORIES", "TERRITOIRE DU NORD", "TERRITORI SETTENTRIONALI", "NORD-TERRITORIEN", "TERRITORIOS DEL NORTE"],
    phrase!["NEW SOUTH WALES", "NOUVELLES GALLES DU SUD", "NUOVO GALLES DEL SUD", "NEU-SÜD-WALES", "NUEVA GALES DEL SUR"],
    phrase!["COLOMBIA", "COLOMBIE", "COLUMBIA", "KOLUMBIEN", "COLOMBIA"],
    phrase!["PERU", "PEROU", "PERU'", "PERU", "PERU"],
    phrase!["ARGENTINA", "ARGENTINE", "ARGENTINA", "ARGENTINIEN", "ARGENTINA"],
    phrase!["URUGUAY", "URUGUAY", "URUGUAY", "URUGUAY", "URUGUAY"],
    phrase!["PARAGUAY", "PARAGUAY", "PARAGUAY", "PARAGUAY", "PARAGUAY"],
    phrase!["BRAZIL", "BRESIL", "BRASILE", "BRASILIEN", "BRASIL"],
    phrase!["VENEZUALA", "VENEZUELA", "VENEZUELA", "VENEZUELA", "VENEZUELA"],
    phrase!["MEXICO", "MEXIQUE", "MESSICO", "MEXIKO", "MEXICO"],
    phrase!["SOUTHERN STATES", "ETATS DU SUD", "STATI DEL SUD", "SÜDSTAATEN", "ESTADOS DEL SUR"],
    phrase!["CALIFORNIA", "CALIFORNIE", "CALIFORNIA", "KALIFORNIEN", "CALIFORNIA"],
    phrase!["COLORADO", "COLORADO", "COLORADO", "COLORADO", "COLORADO"],
    phrase!["NEW ENGLAND", "NOUVELLE ANGLETERRE", "NUOVA INGHILTERRA", "NEU-ENGLAND", "NUEVA INGLATERRA"],
    phrase!["MID WEST", "MIDWEST", "STATI MEDIO-OCCIDENTALI", "MITTELWESTEN", "MEDIO OESTE"],
    phrase!["ROCKIES", "MONTAGNES ROCHEUSES", "MONTAGNE ROCCIOSE", "ROCKY MOUNTAINS", "LAS ROCOSAS"],
    phrase!["ATLANTIC ACCELERATOR", "ACCELERATEUR DE L'ATLANTIQUE", "ACCELERATORE ATLANTICO", "STATION ATLANTIS", "ACELERADOR ATLANTICO"],
];
