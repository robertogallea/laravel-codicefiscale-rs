//! The fixed list of retired birthplace codes no downloadable source carries
//! (ADR-0004), ported from the PHP package's `RetiredBirthPlaces` at 3.2.0.
//!
//! A closed set of historical facts, not a snapshot of a downloadable dataset:
//! an entry leaves the list once a source carries its code. The comment on each
//! domestic entry is the source note PHP records for its name and province.
//!
//! Country codes follow ADR-0005: (1) a retired code of a country that still
//! exists takes that country's current code; (2) a ceased entity with its own
//! former ISO alpha-3 code takes that code; (3) otherwise the code of the
//! state the territory belongs to today. Foreign eras are maximally wide from
//! 1900-01-01 (the convention of MAECI rows); domestic eras from 1861-03-17,
//! both open-ended, so every entry is always attributable.

use crate::birthplace::BirthPlace;
use crate::sources::istat::{DOMESTIC_VALID_FROM, FOREIGN_VALID_FROM};

/// code, name, ISO alpha-3.
const FOREIGN: [(&str, &str, &str); 45] = [
    ("Z136", "GEORGIA", "GEO"),
    ("Z137", "ARMENIA", "ARM"),
    ("Z141", "AZERBAIGIAN", "AZE"),
    ("Z142", "KIRGHIZISTAN", "KGZ"),
    ("Z143", "UZBEKISTAN", "UZB"),
    ("Z147", "TAGIKISTAN", "TJK"),
    ("Z151", "TURKMENISTAN", "TKM"),
    ("Z152", "KAZAKISTAN", "KAZ"),
    ("Z230", "MALAYSIA", "MYS"),
    ("Z239", "SIKKIM", "SKM"),
    ("Z244", "VIETNAM DEL SUD", "VNM"),
    ("Z245", "VIETNAM DEL NORD", "VDR"),
    ("Z346", "TERRITORIO FRANCESE DEGLI AFAR E DEGLI ISSA", "AFI"),
    ("Z517", "PANAMA ZONA DEL CANALE", "PCZ"),
    ("Z712", "MIDWAY (ISOLE)", "MID"),
    ("Z124", "NORMANNE (ISOLE) O ISOLE DEL CANALE", "GBR"),
    ("Z201", "ARABIA MERIDIONALE FEDERAZIONE", "YEM"),
    ("Z202", "ARABIA MERIDIONALE PROTETTORATO", "YEM"),
    ("Z218", "GAZA (TERRITORIO DI)", "PSE"),
    ("Z238", "RYUKYU (ISOLE)", "JPN"),
    ("Z303", "BASUTOLAND-SUD AFRICA BRITANNICO", "LSO"),
    ("Z304", "BECIUANIA-SUD AFRICA BRITANNICO", "BWA"),
    ("Z323", "IFNI", "MAR"),
    ("Z350", "TANGANICA", "TZA"),
    ("Z362", "SAHARA MERIDIONALE", "ESH"),
    ("Z363", "SAHARA SETTENTRIONALE", "ESH"),
    ("Z364", "BOPHUTHATSWANA", "ZAF"),
    ("Z365", "TRANSKEI", "ZAF"),
    ("Z367", "CISKEI", "ZAF"),
    ("Z500", "ANTILLE BRITANNICHE", "GBR"),
    ("Z521", "ANTILLE BRITANNICHE", "GBR"),
    ("Z701", "CAROLINE (ISOLE)", "FSM"),
    ("Z707", "IRIAN OCCIDENTALE", "IDN"),
    ("Z708", "MACQUARIE (ISOLE)", "AUS"),
    ("Z721", "ISOLE CILENE (PASQUA E SALA Y GOMEZ)", "CHL"),
    ("Z800", "DIPENDENZE CANADESI", "CAN"),
    ("Z801", "DIPENDENZE NORVEGESI ARTICHE", "NOR"),
    ("Z802", "DIPENDENZE SOVIETICHE", "RUS"),
    ("Z900", "DIPENDENZE AUSTRALIANE", "AUS"),
    ("Z901", "DIPENDENZE BRITANNICHE", "GBR"),
    ("Z902", "DIPENDENZE FRANCESI", "FRA"),
    ("Z903", "DIPENDENZE NEOZELANDESI", "NZL"),
    ("Z904", "DIPENDENZE NORVEGESI ANTARTICHE", "NOR"),
    ("Z905", "DIPENDENZE STATUNITENSI", "USA"),
    ("Z906", "DIPENDENZE SUDAFRICANE", "ZAF"),
];

/// code, name, province. The comment is the name note, then the province note.
const DOMESTIC: [(&str, &str, &str); 70] = [
    // name: Allegato A; province: ANPR I355 Santo Spirito della Bainsizza
    ("B930", "CA' SANTO SPIRITO DELLA BAINSIZZA", "GO"),
    // name: Allegato A; province: ANPR F485 Paugnano
    ("G380", "PAUGNANO", "PL"),
    // name: Allegato A; province: ANPR F378 Rupingrande
    ("H237", "RUPINGRANDE", "TS"),
    // name: maintainer (2026-11-16); not in Allegato A (2013); province: ANPR B145 Colle Isarco; maintainer (2026-11-16): merged into Brennero in 1929
    ("M306", "COLLE ISARCO", "BZ"),
    // name: Allegato A; province: maintainer (2026-11-16): Montemaggiore, PU; ANPR F555 Montemaggiore al Metauro
    ("F554", "MONTEMAGGIORE", "PU"),
    // name: Allegato A; province: maintainer (2026-11-16): Canale, CN, whose current code is ANPR B573
    ("M222", "CANALE", "CN"),
    // name: Allegato A; province: maintainer (2026-11-16): Bono, SS, whose current code is ANPR A977
    ("M219", "BONO", "SS"),
    // name: Allegato A; province: Legge 1862 n. 1009: merged into Carpiano (MI)
    ("A362", "ARCAGNANO", "MI"),
    // name: Allegato A; province: Legge 1862 n. 1009: merged into Carpiano (MI)
    ("M205", "ZUNICO", "MI"),
    // name: Allegato A; province: Legge 1862 n. 1009: merged into Due Miglia, now part of Cremona
    ("I149", "SAN SAVINO", "CR"),
    // name: Allegato A; province: maintainer (2026-11-16): now part of Palazzo Pignano
    ("C026", "CASCINE", "CR"),
    // name: Allegato A; province: maintainer (2026-11-16): now part of Palazzo Pignano
    ("D904", "GANDINI", "CR"),
    // name: Allegato A; province: maintainer (2026-11-16): now a frazione of Stagno Lombardo
    ("D979", "GERE DEL PESCE", "CR"),
    // name: Allegato A; province: maintainer (2026-11-16): now a frazione of Stagno Lombardo
    ("I966", "STRACONDOLO", "CR"),
    // name: Allegato A; province: OSM: Casanova del Morbasco, Sesto ed Uniti
    ("M224", "CASANOVA DEL MORBASCO", "CR"),
    // name: Allegato A; province: maintainer (2026-11-16): Credera con Rovereto, CR
    ("M252", "CREDERA CON ROVERETO", "CR"),
    // name: Allegato A; province: maintainer (2026-11-16): a variant of Castegnate Olona (ISTAT C054), now part of Castellanza
    ("C042", "CASTAGNATE OLONA", "VA"),
    // name: Allegato A; province: OSM: Jerago, Jerago con Orago
    ("E383", "JERAGO", "VA"),
    // name: Allegato A; province: OSM: Jerago, Jerago con Orago, and Besnate, both VA
    ("E384", "JERAGO CON BESNATE", "VA"),
    // name: Allegato A; province: OSM: Montonate, Mornago
    ("F684", "MONTONATE", "VA"),
    // name: Allegato A; province: OSM: Pessano, Pessano con Bornago
    ("G501", "PESSANO", "MI"),
    // name: Allegato A; province: maintainer (2026-11-16): now a frazione of Santa Maria Maggiore
    ("D129", "CRANA", "VB"),
    // name: Allegato A and the maintainer; 2.3.1 says CROGNALETO; province: ANPR D177 Crodo and F790 Mozzio; Crodo lies in VB
    ("D178", "CRODO MOZZIO", "VB"),
    // name: Allegato A; province: OSM: Prestinone, Craveggia
    ("H051", "PRESTINONE", "VB"),
    // name: Allegato A; province: ANPR I365 Santo Stefano al Mare, which has no era from 1928 to 1954
    ("I366", "SANTO STEFANO AL MARE CON CASTELLARO", "IM"),
    // name: Allegato A; province: ANPR L599 Vallecrosia
    ("L600", "VALLECROSIA CON SAN BIAGIO DELLA CIMA", "IM"),
    // name: Allegato A; province: ANPR E004 Ghilarza and A007 Abbasanta
    ("E005", "GHILARZA-ABBASANTA", "OR"),
    // name: Allegato A; province: OSM: Goriano Valli, Tione degli Abruzzi
    ("E097", "GORIANO VALLI", "AQ"),
    // name: Allegato A; province: maintainer (2026-11-16): now a frazione of Prata d'Ansidonia
    ("I055", "SAN NICANDRO D'AQUILA", "AQ"),
    // name: Allegato A; province: maintainer (2026-11-16): Foppa, PV
    ("D687", "FOPPA", "PV"),
    // name: Allegato A; province: OSM: Balbido, Bleggio Superiore
    ("M215", "BALBIDO", "TN"),
    // name: Allegato A; province: OSM: Ballino, Fiavè
    ("M216", "BALLINO", "TN"),
    // name: Allegato A; province: OSM: Barcesino, Ledro
    ("M217", "BARCESINO", "TN"),
    // name: Allegato A; province: OSM: Storo; Bondone, its neighbour, is TN too
    ("M218", "BONDONE STORO", "TN"),
    // name: Allegato A; province: OSM: Brancolino, Nogaredo
    ("M220", "BRANCOLINO", "TN"),
    // name: Allegato A; province: OSM: Brusino, Cavedine
    ("M221", "BRUSINO", "TN"),
    // name: Allegato A; province: OSM: Cares, Comano Terme
    ("M223", "CARES", "TN"),
    // name: Allegato A; province: maintainer (2026-11-16): now part of Primiero San Martino di Castrozza
    ("M225", "CASTELPIETRA", "TN"),
    // name: Allegato A; province: OSM: Cavrasto, Bleggio Superiore
    ("M226", "CAVRASTO", "TN"),
    // name: Allegato A; province: OSM: Comighello, Comano Terme
    ("M227", "COMIGHELLO", "TN"),
    // name: Allegato A; province: OSM: Dasindo, Comano Terme
    ("M228", "DASINDO", "TN"),
    // name: Allegato A; province: OSM: Duvredo, Comano Terme
    ("M229", "DUVREDO", "TN"),
    // name: Allegato A; province: OSM: Favrio, Fiavè
    ("M230", "FAVRIO", "TN"),
    // name: Allegato A; province: OSM: Godenzo, Comano Terme
    ("M231", "GODENZO", "TN"),
    // name: Allegato A; province: OSM: Laguna-Mustè, Dro
    ("M232", "LAGUNA MUSTE'", "TN"),
    // name: Allegato A; province: OSM: Larido, Bleggio Superiore
    ("M233", "LARIDO", "TN"),
    // name: Allegato A; province: OSM: Lases, Lona-Lases
    ("M234", "LASES", "TN"),
    // name: Allegato A; province: OSM: Lona, Lona-Lases
    ("M235", "LONA", "TN"),
    // name: Allegato A; province: OSM: Madice, Bleggio Superiore
    ("M236", "MADICE", "TN"),
    // name: Allegato A; province: OSM: Mala, Sant'Orsola Terme
    ("M237", "MALA", "TN"),
    // name: Allegato A; province: OSM: Menas, Mezzana
    ("M238", "MENAS", "TN"),
    // name: Allegato A; province: OSM: Montevaccino, Trento
    ("M239", "MONTEVACCINO", "TN"),
    // name: Allegato A; province: OSM: Ortisè, Mezzana
    ("M240", "ORTISE'", "TN"),
    // name: Allegato A; province: OSM: Poia, Comano Terme
    ("M241", "POIA", "TN"),
    // name: Allegato A; province: Tuttitalia: Balbido-Rango, Bleggio Superiore
    ("M242", "RANGO", "TN"),
    // name: Allegato A; province: OSM: Ronchi, Ala
    ("M243", "RONCHI DI ALA", "TN"),
    // name: Allegato A; province: maintainer (2026-11-16): now a frazione of Rovereto (not Sacco, SA)
    ("M244", "SACCO", "TN"),
    // name: Allegato A; province: OSM: Savignano, Pomarolo
    ("M245", "SAVIGNANO", "TN"),
    // name: Allegato A; province: OSM: Stravino, Cavedine
    ("M246", "STRAVINO", "TN"),
    // name: Allegato A; province: OSM: Tignerone, Comano Terme
    ("M247", "TIGNERONE", "TN"),
    // name: Allegato A; province: OSM: Varano, Mori
    ("M248", "VARANO", "TN"),
    // name: Allegato A; province: OSM: Vigo Cavedine, Cavedine
    ("M249", "VIGO CAVEDINE", "TN"),
    // name: Allegato A; province: OSM: Vigo Lomaso, Comano Terme
    ("M250", "VIGO LOMASO", "TN"),
    // name: Allegato A; province: OSM: Villamontagna, Trento
    ("M251", "VILLAMONTAGNA", "TN"),
    // name: Allegato A; province: maintainer (2026-11-16): Albaro Vescovà, now Skofije, Koper; Capodistria was PL (ANPR B665)
    ("A141", "ALBARO VESCOVA", "PL"),
    // name: Allegato A; province: maintainer (2026-11-16): Istria, merged into Cherso in 1928 (ANPR C601 Cherso: PL)
    ("H993", "SAN MARTINO IN VALLE", "PL"),
    // name: Allegato A; province: OSM: Fasana/Fazana, Istria; Istria was the province of Pola (ANPR G778 PL)
    ("D507", "FASANA", "PL"),
    // name: Allegato A; province: Istria was the province of Pola (ANPR G915 Portole, E183 Grisignana: PL)
    ("M296", "PIEMONTE D'ISTRIA", "PL"),
    // name: Allegato A; province: maintainer (2026-11-16): the former province of Fiume (ANPR sigla FU, as for M254 Valsantamarina)
    ("M293", "VEGLIA", "FU"),
    // name: maintainer (2026-11-16); not in Allegato A (2013); province: maintainer (2026-11-16): the province of Zara in 1941-1943 (ANPR sigla ZA, as for M149 Zara)
    ("M310", "SEBENICO", "ZA"),
];

/// Every retired birthplace code, domestic first, then foreign, each in the
/// PHP list's order. Always added to a dataset (ADR-0004); a downloaded source
/// carrying the same code wins.
pub fn retired_birth_places() -> Vec<BirthPlace> {
    let domestic = DOMESTIC
        .iter()
        .map(|&(code, name, province)| BirthPlace::Domestic {
            code: code.parse().expect("the retired list holds valid codes"),
            name: name.to_owned(),
            province: province.to_owned(),
            istat_code: None,
            valid_from: DOMESTIC_VALID_FROM,
            valid_to: None,
        });
    let foreign = FOREIGN
        .iter()
        .map(|&(code, name, country)| BirthPlace::Foreign {
            code: code.parse().expect("the retired list holds valid codes"),
            name: name.to_owned(),
            country: country
                .parse()
                .expect("the retired list holds valid countries"),
            valid_from: FOREIGN_VALID_FROM,
            valid_to: None,
        });
    domestic.chain(foreign).collect()
}
