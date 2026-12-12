use gedcom_viewer::gedcom::{GedcomData, parse_gedcom, read_gedcom_file};
use std::path::Path;

fn load_synthetic_forest() -> GedcomData {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    read_gedcom_file(&path).expect("failed to read synthetic-forest.ged")
}

#[test]
fn reads_synthetic_forest_individuals() {
    let data = load_synthetic_forest();

    assert_eq!(data.individuals.len(), 12);

    let arthur = &data.individuals[0];
    assert_eq!(arthur.id, "@I1000000000000000001@");
    assert_eq!(arthur.full_name.as_deref(), Some("Arthur /Pendelton/"));
    assert_eq!(arthur.given_name.as_deref(), Some("Arthur"));
    assert_eq!(arthur.surname.as_deref(), Some("Pendelton"));
    assert_eq!(arthur.gender.as_deref(), Some("M"));
    assert_eq!(arthur.birth_date.as_deref(), Some("14 MAY 1968"));
    assert_eq!(arthur.death_date, None);
    assert_eq!(arthur.famc, vec!["@F1000000000000000002@"]);
    assert_eq!(arthur.fams, vec!["@F1000000000000000001@"]);

    // Multiple NAME tags: primary name should be preserved.
    let clara = &data.individuals[1];
    assert_eq!(clara.id, "@I1000000000000000002@");
    assert_eq!(clara.given_name.as_deref(), Some("Clara"));
    assert_eq!(clara.surname.as_deref(), Some("Varga"));
    assert_eq!(clara.gender.as_deref(), Some("F"));
    assert_eq!(clara.birth_date.as_deref(), Some("22 AUG 1970"));
}

#[test]
fn reads_synthetic_forest_dates_and_utf8() {
    let data = load_synthetic_forest();

    // Deceased individual with BIRT, DEAT, and BURI dates.
    let edward = &data.individuals[4];
    assert_eq!(edward.id, "@I1000000000000000005@");
    assert_eq!(edward.given_name.as_deref(), Some("Edward"));
    assert_eq!(edward.surname.as_deref(), Some("Pendelton"));
    assert_eq!(edward.birth_date.as_deref(), Some("11 NOV 1938"));
    assert_eq!(edward.death_date.as_deref(), Some("04 DEC 2012"));

    // Approximate / before dates and UTF-8 names.
    let istvan = &data.individuals[6];
    assert_eq!(istvan.given_name.as_deref(), Some("István"));
    assert_eq!(istvan.birth_date.as_deref(), Some("ABT 1940"));
    assert_eq!(istvan.death_date.as_deref(), Some("BEF 2010"));

    let erzsebet = &data.individuals[7];
    assert_eq!(erzsebet.given_name.as_deref(), Some("Erzsébet"));
    assert_eq!(erzsebet.surname.as_deref(), Some("Kovács"));
    assert_eq!(erzsebet.birth_date.as_deref(), Some("JUN 1943"));

    // Individual without birth or death dates.
    let oliver = &data.individuals[11];
    assert_eq!(oliver.given_name.as_deref(), Some("Oliver"));
    assert_eq!(oliver.birth_date, None);
    assert_eq!(oliver.death_date, None);
}

#[test]
fn reads_synthetic_forest_families_and_submitters() {
    let data = load_synthetic_forest();

    assert_eq!(data.families.len(), 5);
    assert_eq!(data.submitters.len(), 2);

    let fam1 = &data.families[0];
    assert_eq!(fam1.id, "@F1000000000000000001@");
    assert_eq!(fam1.husband.as_deref(), Some("@I1000000000000000001@"));
    assert_eq!(fam1.wife.as_deref(), Some("@I1000000000000000002@"));
    assert_eq!(
        fam1.children,
        vec!["@I1000000000000000003@", "@I1000000000000000004@"]
    );
    assert_eq!(fam1.marriage_date.as_deref(), Some("16 AUG 1994"));
    assert_eq!(fam1.divorce_date, None);

    let fam4 = &data.families[3];
    assert_eq!(fam4.marriage_date.as_deref(), Some("18 JUN 2022"));
    assert_eq!(fam4.divorce_date.as_deref(), Some("20 APR 2026"));

    assert_eq!(data.submitters[0].id, "@S1000000000000000001@");
    assert_eq!(data.submitters[0].name.as_deref(), Some("Arthur Pendelton"));
    assert_eq!(data.submitters[1].id, "@S1000000000000000002@");
    assert_eq!(data.submitters[1].name.as_deref(), Some("Julian Pendelton"));
}

#[test]
fn parses_name_without_givn_surn_and_handles_edge_cases() {
    let input = "\u{feff}0 HEAD\n\n1 CHAR UTF-8\n0 @X1@ NOTE\n0 @I1@ INDI\n1 NAME Alice /Smith/\n1 SEX F\n0 @I2@ INDI\n1 NAME Madonna\n0 @F1@ FAM\n1 NOTE ignored\n2 DATE 1 JAN 2000\n0 TRLR\n";
    let data = parse_gedcom(input);

    assert_eq!(data.individuals.len(), 2);
    assert_eq!(data.individuals[0].given_name.as_deref(), Some("Alice"));
    assert_eq!(data.individuals[0].surname.as_deref(), Some("Smith"));
    assert_eq!(data.individuals[0].gender.as_deref(), Some("F"));

    assert_eq!(data.individuals[1].given_name.as_deref(), Some("Madonna"));
    assert_eq!(data.individuals[1].surname, None);

    assert_eq!(data.families.len(), 1);
    assert_eq!(data.families[0].marriage_date, None);
    assert_eq!(data.families[0].divorce_date, None);
}

#[test]
fn returns_error_for_missing_file() {
    let err = read_gedcom_file("tests/data/does-not-exist.ged");
    assert!(err.is_err());
}

#[test]
fn parses_detailed_individual_fields() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/synthetic-forest.ged");
    let data = read_gedcom_file(&path).unwrap();

    let arthur = &data.individuals[0];
    assert_eq!(arthur.married_name.as_deref(), Some("Pendelton"));
    assert_eq!(
        arthur.birth_place.as_deref(),
        Some("Bristol, United Kingdom")
    );
    assert_eq!(arthur.occupations, vec!["Software Architect"]);
    assert_eq!(arthur.residences, vec!["Bristol"]);
    assert_eq!(arthur.emails, vec!["arthur.pendelton@example.org"]);

    let julian = &data.individuals[2];
    assert_eq!(julian.nickname.as_deref(), Some("Jules"));

    let edward = &data.individuals[4];
    assert_eq!(edward.prefix.as_deref(), Some("Dr."));
    assert_eq!(
        edward.birth_place.as_deref(),
        Some("Bath, Somerset, United Kingdom")
    );
    assert_eq!(
        edward.death_place.as_deref(),
        Some("Bristol, United Kingdom")
    );
    assert_eq!(edward.burial_date.as_deref(), Some("09 DEC 2012"));
    assert_eq!(edward.occupations, vec!["Physician"]);
    assert_eq!(
        edward.notes,
        vec![
            "{geni:about_me} Served as chief physician at Bristol Royal Infirmary.\n\nPublished monographs on preventive cardiology."
        ]
    );

    let thomas = &data.individuals[9];
    assert_eq!(
        thomas.notes,
        vec![
            "{geni:about_me} Civil engineer in Bristol; worked on harbor bridges and municipal waterworks."
        ]
    );

    // Residence without PLAC falls back to ADDR subfields.
    let resi_addr =
        parse_gedcom("0 @I1@ INDI\n1 RESI\n2 ADDR\n3 CITY Lyon\n3 CTRY France\n0 TRLR\n");
    assert_eq!(resi_addr.individuals[0].residences, vec!["Lyon, France"]);

    // BIRT and DEAT with 2 PLAC.
    let plac_data =
        parse_gedcom("0 @I1@ INDI\n1 BIRT\n2 PLAC Oxford\n1 DEAT\n2 PLAC Cambridge\n0 TRLR\n");
    assert_eq!(
        plac_data.individuals[0].birth_place.as_deref(),
        Some("Oxford")
    );
    assert_eq!(
        plac_data.individuals[0].death_place.as_deref(),
        Some("Cambridge")
    );

    // RFN and Geni URL.
    assert_eq!(arthur.rfn.as_deref(), Some("geni:1000000000000000001"));
    assert_eq!(
        arthur.geni_url().as_deref(),
        Some("https://www.geni.com/people/Arthur-Pendelton/1000000000000000001")
    );
    assert_eq!(plac_data.individuals[0].geni_url(), None);

    let non_geni = parse_gedcom("0 @I1@ INDI\n1 RFN custom:123\n0 TRLR\n");
    assert_eq!(non_geni.individuals[0].geni_url(), None);

    let gabor = parse_gedcom(
        "0 @I1@ INDI\n1 NAME Gábor /Szabó/\n2 GIVN Gábor\n2 SURN Szabó\n1 RFN geni:6000000012075133207\n0 TRLR\n",
    );
    assert_eq!(
        gabor.individuals[0].geni_url().as_deref(),
        Some("https://www.geni.com/people/G%C3%A1bor-Szab%C3%B3/6000000012075133207")
    );

    let given_only = parse_gedcom("0 @I1@ INDI\n1 NAME Cher\n1 RFN geni:42\n0 TRLR\n");
    assert_eq!(
        given_only.individuals[0].geni_url().as_deref(),
        Some("https://www.geni.com/people/Cher/42")
    );

    let surname_only = parse_gedcom("0 @I1@ INDI\n1 NAME /Doe/\n1 RFN geni:43\n0 TRLR\n");
    assert_eq!(
        surname_only.individuals[0].geni_url().as_deref(),
        Some("https://www.geni.com/people/Doe/43")
    );

    let nameless = parse_gedcom("0 @I1@ INDI\n1 RFN geni:44\n0 TRLR\n");
    assert_eq!(
        nameless.individuals[0].geni_url().as_deref(),
        Some("https://www.geni.com/people/44")
    );
}
