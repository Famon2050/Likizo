//! The language each employee is written to in. English is the default and uses the templates the
//! officer can edit. The other languages have built-in wording, which a template named
//! "Leave Approved [sw]" (or "SMS: Leave Approved [sw]") replaces.
use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

/// (code, name)
pub const LANGUAGES: [(&str, &str); 5] = [("en", "English"), ("sw", "Swahili"), ("fr", "French"), ("es", "Spanish"), ("de", "German")];

pub fn name(code: &str) -> &'static str {
    LANGUAGES.iter().find(|(c, _)| *c == code).map_or("English", |(_, n)| n)
}

pub fn of(conn: &Connection, employee_id: &str) -> String {
    conn.query_row("SELECT language FROM employees WHERE id = ?1", params![employee_id], |r| r.get(0)).unwrap_or_else(|_| "en".into())
}

pub fn set(conn: &Connection, employee_id: &str, code: &str) -> Result<(), String> {
    if !LANGUAGES.iter().any(|(c, _)| *c == code) { return Err("Choose one of the listed languages.".into()); }
    let stamp = chrono::Utc::now().to_rfc3339();
    let changed = conn.execute("UPDATE employees SET language = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL", params![code, stamp, employee_id]).map_err(|e| e.to_string())?;
    if changed == 0 { return Err("Employee not found".into()); }
    conn.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), 'UPDATE_EMPLOYEE_LANGUAGE', 'employees', ?2, ?3, ?4, ?4, 'local')",
        params![uuid::Uuid::now_v7().to_string(), employee_id, format!("Messages now in {}", name(code)), stamp],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

const MONTHS_SW: [&str; 12] = ["Januari", "Februari", "Machi", "Aprili", "Mei", "Juni", "Julai", "Agosti", "Septemba", "Oktoba", "Novemba", "Desemba"];
const MONTHS_FR: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const MONTHS_ES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
const MONTHS_DE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/// "2027-03-01" as a person reading `code` writes it. Anything that is not a date is returned unchanged.
pub fn date(code: &str, ymd: &str) -> String {
    let Ok(d) = NaiveDate::parse_from_str(ymd.trim(), "%Y-%m-%d") else { return ymd.to_string() };
    let (day, m, year) = (d.day(), d.month0() as usize, d.year());
    match code {
        "sw" => format!("{day} {} {year}", MONTHS_SW[m]),
        "fr" => format!("{day} {} {year}", MONTHS_FR[m]),
        "es" => format!("{day} de {} de {year}", MONTHS_ES[m]),
        "de" => format!("{day}. {} {year}", MONTHS_DE[m]),
        _ => d.format("%-d %b %Y").to_string(),
    }
}

/// The usual leave types translated; a type the organisation named itself stays as written.
pub fn leave_type(code: &str, name: &str) -> String {
    const TYPES: [(&str, [&str; 4]); 7] = [
        ("annual", ["Likizo ya mwaka", "Congé annuel", "Vacaciones anuales", "Jahresurlaub"]),
        ("sick", ["Likizo ya ugonjwa", "Congé maladie", "Baja por enfermedad", "Krankheitsurlaub"]),
        ("maternity", ["Likizo ya uzazi", "Congé maternité", "Permiso de maternidad", "Mutterschaftsurlaub"]),
        ("paternity", ["Likizo ya uzazi (baba)", "Congé paternité", "Permiso de paternidad", "Vaterschaftsurlaub"]),
        ("compassionate", ["Likizo ya dharura", "Congé exceptionnel", "Permiso por motivos familiares", "Sonderurlaub"]),
        ("study", ["Likizo ya masomo", "Congé de formation", "Permiso de estudios", "Bildungsurlaub"]),
        ("unpaid", ["Likizo bila malipo", "Congé sans solde", "Permiso sin sueldo", "Unbezahlter Urlaub"]),
    ];
    let column = match code { "sw" => 0, "fr" => 1, "es" => 2, "de" => 3, _ => return name.to_string() };
    let lower = name.to_lowercase();
    let key = lower.trim().trim_end_matches("leave").trim();
    TYPES.iter().find(|(k, _)| *k == key).map_or_else(|| name.to_string(), |(_, t)| t[column].to_string())
}

pub fn no_reason(code: &str) -> &'static str {
    match code {
        "sw" => "Hakuna sababu iliyotolewa.",
        "fr" => "Aucun motif n’a été indiqué.",
        "es" => "No se indicó ningún motivo.",
        "de" => "Es wurde kein Grund angegeben.",
        _ => "No reason was given.",
    }
}

/// Built-in email wording (subject, message) for the messages Likizo sends to employees by itself.
pub fn email(code: &str, template: &str) -> Option<(&'static str, &'static str)> {
    Some(match (code, template) {
        ("sw", "Receipt Acknowledgment") => ("Ombi la likizo limepokelewa: {{reference}}", "Habari {{employee_name}},\n\nOmbi lako la likizo limepokelewa na kusajiliwa kwenye Likizo.\n\nNambari ya kumbukumbu: {{reference}}\nAina ya likizo: {{leave_type}}\nTarehe ulizoomba: {{start_date}} hadi {{end_date}}\nTarehe ya kuripoti kazini: {{reporting_date}}\nSiku ulizoomba: {{days}}\n\nIdara ya rasilimali watu itapitia ombi lako na huenda ikaomba maelezo zaidi.\nTafadhali taja {{reference}} ukituandikia kuhusu ombi hili."),
        ("sw", "Leave Approved") => ("Likizo imeidhinishwa: {{start_date}} hadi {{end_date}} ({{reference}})", "Habari {{employee_name}},\n\nOmbi lako la likizo limeidhinishwa.\n\nNambari ya kumbukumbu: {{reference}}\nTarehe zilizoidhinishwa: {{start_date}} hadi {{end_date}}\nTarehe ya kuripoti kazini: {{reporting_date}}\nSiku zilizokatwa: {{days}}\n\nTafadhali ripoti kazini tarehe {{reporting_date}}."),
        ("sw", "Leave Rejected") => ("Ombi la likizo halijaidhinishwa: {{reference}}", "Habari {{employee_name}},\n\nOmbi lako la likizo halijaidhinishwa.\nSababu: {{decision_reason}}\n\nSalio lako la likizo halijabadilika."),
        ("sw", "Leave Cancelled") => ("Likizo imefutwa: {{reference}}", "Habari {{employee_name}},\n\nLikizo ifuatayo imefutwa.\nNambari ya kumbukumbu: {{reference}}\nTarehe za awali: {{start_date}} hadi {{end_date}}\n\nSiku zilizorejeshwa kwenye salio: {{days}}"),
        ("sw", "Return Reminder") => ("Kurudi kazini tarehe {{reporting_date}} ({{reference}})", "Habari {{employee_name}},\n\nTunakukumbusha kwamba likizo yako inaisha hivi karibuni.\nTarehe ya kuripoti kazini: {{reporting_date}}\n\nTafadhali ripoti kazini tarehe {{reporting_date}}."),

        ("fr", "Receipt Acknowledgment") => ("Demande de congé reçue : {{reference}}", "Bonjour {{employee_name}},\n\nVotre demande de congé a bien été reçue et enregistrée dans Likizo.\n\nRéférence : {{reference}}\nType de congé : {{leave_type}}\nDates demandées : du {{start_date}} au {{end_date}}\nDate de reprise : {{reporting_date}}\nNombre de jours : {{days}}\n\nLes ressources humaines examineront la demande et pourront vous demander des précisions.\nMerci de rappeler la référence {{reference}} dans vos messages."),
        ("fr", "Leave Approved") => ("Congé approuvé : du {{start_date}} au {{end_date}} ({{reference}})", "Bonjour {{employee_name}},\n\nVotre demande de congé a été approuvée.\n\nRéférence : {{reference}}\nDates approuvées : du {{start_date}} au {{end_date}}\nDate de reprise : {{reporting_date}}\nJours décomptés : {{days}}\n\nMerci de reprendre le travail le {{reporting_date}}."),
        ("fr", "Leave Rejected") => ("Demande de congé non approuvée : {{reference}}", "Bonjour {{employee_name}},\n\nVotre demande de congé n’a pas été approuvée.\nMotif : {{decision_reason}}\n\nVotre solde de congés reste inchangé."),
        ("fr", "Leave Cancelled") => ("Congé annulé : {{reference}}", "Bonjour {{employee_name}},\n\nLe congé suivant a été annulé.\nRéférence : {{reference}}\nDates initiales : du {{start_date}} au {{end_date}}\n\nJours recrédités sur votre solde : {{days}}"),
        ("fr", "Return Reminder") => ("Reprise du travail le {{reporting_date}} ({{reference}})", "Bonjour {{employee_name}},\n\nVotre congé se termine bientôt.\nDate de reprise : {{reporting_date}}\n\nMerci de reprendre le travail le {{reporting_date}}."),

        ("es", "Receipt Acknowledgment") => ("Solicitud de permiso recibida: {{reference}}", "Hola {{employee_name}}:\n\nHemos recibido y registrado en Likizo su solicitud de permiso.\n\nReferencia: {{reference}}\nTipo de permiso: {{leave_type}}\nFechas solicitadas: del {{start_date}} al {{end_date}}\nFecha de reincorporación: {{reporting_date}}\nDías solicitados: {{days}}\n\nRecursos Humanos revisará la solicitud y puede pedirle más información.\nIndique la referencia {{reference}} si nos escribe sobre ella."),
        ("es", "Leave Approved") => ("Permiso aprobado: del {{start_date}} al {{end_date}} ({{reference}})", "Hola {{employee_name}}:\n\nSu solicitud de permiso ha sido aprobada.\n\nReferencia: {{reference}}\nFechas aprobadas: del {{start_date}} al {{end_date}}\nFecha de reincorporación: {{reporting_date}}\nDías descontados: {{days}}\n\nDebe reincorporarse al trabajo el {{reporting_date}}."),
        ("es", "Leave Rejected") => ("Solicitud de permiso no aprobada: {{reference}}", "Hola {{employee_name}}:\n\nSu solicitud de permiso no ha sido aprobada.\nMotivo: {{decision_reason}}\n\nSu saldo de días no ha cambiado."),
        ("es", "Leave Cancelled") => ("Permiso cancelado: {{reference}}", "Hola {{employee_name}}:\n\nSe ha cancelado el siguiente permiso.\nReferencia: {{reference}}\nFechas originales: del {{start_date}} al {{end_date}}\n\nDías devueltos a su saldo: {{days}}"),
        ("es", "Return Reminder") => ("Vuelta al trabajo el {{reporting_date}} ({{reference}})", "Hola {{employee_name}}:\n\nLe recordamos que su permiso termina pronto.\nFecha de reincorporación: {{reporting_date}}\n\nDebe reincorporarse al trabajo el {{reporting_date}}."),

        ("de", "Receipt Acknowledgment") => ("Urlaubsantrag eingegangen: {{reference}}", "Guten Tag {{employee_name}},\n\nIhr Urlaubsantrag ist eingegangen und wurde in Likizo erfasst.\n\nAktenzeichen: {{reference}}\nUrlaubsart: {{leave_type}}\nBeantragter Zeitraum: {{start_date}} bis {{end_date}}\nErster Arbeitstag danach: {{reporting_date}}\nBeantragte Tage: {{days}}\n\nDie Personalabteilung prüft den Antrag und meldet sich, falls Angaben fehlen.\nBitte nennen Sie {{reference}}, wenn Sie uns dazu schreiben."),
        ("de", "Leave Approved") => ("Urlaub genehmigt: {{start_date}} bis {{end_date}} ({{reference}})", "Guten Tag {{employee_name}},\n\nIhr Urlaubsantrag wurde genehmigt.\n\nAktenzeichen: {{reference}}\nGenehmigter Zeitraum: {{start_date}} bis {{end_date}}\nErster Arbeitstag danach: {{reporting_date}}\nAbgezogene Tage: {{days}}\n\nBitte erscheinen Sie am {{reporting_date}} wieder zur Arbeit."),
        ("de", "Leave Rejected") => ("Urlaubsantrag nicht genehmigt: {{reference}}", "Guten Tag {{employee_name}},\n\nIhr Urlaubsantrag wurde nicht genehmigt.\nGrund: {{decision_reason}}\n\nIhr Urlaubskonto bleibt unverändert."),
        ("de", "Leave Cancelled") => ("Urlaub storniert: {{reference}}", "Guten Tag {{employee_name}},\n\nder folgende Urlaub wurde storniert.\nAktenzeichen: {{reference}}\nUrsprünglicher Zeitraum: {{start_date}} bis {{end_date}}\n\nDem Urlaubskonto gutgeschriebene Tage: {{days}}"),
        ("de", "Return Reminder") => ("Wieder im Dienst am {{reporting_date}} ({{reference}})", "Guten Tag {{employee_name}},\n\nIhr Urlaub endet bald.\nErster Arbeitstag: {{reporting_date}}\n\nBitte erscheinen Sie am {{reporting_date}} wieder zur Arbeit."),
        _ => return None,
    })
}

/// Built-in SMS wording. Only characters from the basic SMS alphabet, so a text does not cost double.
pub fn sms(code: &str, template: &str) -> Option<&'static str> {
    Some(match (code, template) {
        ("sw", "Leave Approved") => "Habari {{employee_name}}, likizo yako {{start_date}} hadi {{end_date}} imeidhinishwa. Ripoti kazini {{reporting_date}}. {{company}}",
        ("sw", "Leave Rejected") => "Habari {{employee_name}}, ombi lako la likizo {{reference}} halijaidhinishwa. Tafadhali onana na HR. {{company}}",
        ("sw", "Leave Cancelled") => "Habari {{employee_name}}, likizo yako {{start_date}} hadi {{end_date}} imefutwa. {{company}}",
        ("sw", "Return Reminder") => "Habari {{employee_name}}, kumbuka kuripoti kazini {{reporting_date}}. {{company}}",
        ("fr", "Leave Approved") => "Bonjour {{employee_name}}, votre congé du {{start_date}} au {{end_date}} est approuvé. Reprise le {{reporting_date}}. {{company}}",
        ("fr", "Leave Rejected") => "Bonjour {{employee_name}}, votre demande de congé {{reference}} est refusée. Voyez les RH. {{company}}",
        ("fr", "Leave Cancelled") => "Bonjour {{employee_name}}, votre congé du {{start_date}} au {{end_date}} est annulé. {{company}}",
        ("fr", "Return Reminder") => "Bonjour {{employee_name}}, rappel: reprise du travail le {{reporting_date}}. {{company}}",
        ("es", "Leave Approved") => "Hola {{employee_name}}, permiso aprobado del {{start_date}} al {{end_date}}. Vuelta al trabajo: {{reporting_date}}. {{company}}",
        ("es", "Leave Rejected") => "Hola {{employee_name}}, su solicitud {{reference}} no fue aprobada. Consulte con RR. HH. {{company}}",
        ("es", "Leave Cancelled") => "Hola {{employee_name}}, se ha cancelado su permiso del {{start_date}} al {{end_date}}. {{company}}",
        ("es", "Return Reminder") => "Hola {{employee_name}}, recuerde volver al trabajo el {{reporting_date}}. {{company}}",
        ("de", "Leave Approved") => "Guten Tag {{employee_name}}, Ihr Urlaub {{start_date}} bis {{end_date}} ist genehmigt. Arbeitsbeginn: {{reporting_date}}. {{company}}",
        ("de", "Leave Rejected") => "Guten Tag {{employee_name}}, Ihr Antrag {{reference}} wurde nicht genehmigt. Bitte bei HR melden. {{company}}",
        ("de", "Leave Cancelled") => "Guten Tag {{employee_name}}, Ihr Urlaub {{start_date}} bis {{end_date}} wurde storniert. {{company}}",
        ("de", "Return Reminder") => "Guten Tag {{employee_name}}, bitte denken Sie an Ihren Arbeitsbeginn am {{reporting_date}}. {{company}}",
        _ => return None,
    })
}

/// The officer's own wording for another language, if a template with that name exists.
pub fn own_template(conn: &Connection, name: &str, code: &str) -> Option<(String, String)> {
    conn.query_row(
        "SELECT COALESCE(subject, ''), COALESCE(body_text, '') FROM email_templates WHERE lower(name) = lower(?1) AND deleted_at IS NULL AND active = 1 LIMIT 1",
        params![format!("{name} [{code}]")], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
    ).optional().ok().flatten().filter(|(_, body)| !body.trim().is_empty())
}

#[derive(Serialize, Debug)]
pub struct Cover { pub subject: String, pub message: String }

/// The covering note offered when a leave summary is emailed to the person it is about.
pub fn summary_cover(code: &str, full_name: &str) -> Cover {
    let first = full_name.split_whitespace().next().unwrap_or(full_name);
    let (subject, message) = match code {
        "sw" => (format!("Muhtasari wa likizo wa {full_name}"), format!("Habari {first},\n\nTumeambatisha muhtasari wako wa likizo, pamoja na salio na historia ya likizo. Tafadhali wasiliana na HR ikiwa kuna kitu si sahihi.\n\nWako,\nHR")),
        "fr" => (format!("Récapitulatif des congés de {full_name}"), format!("Bonjour {first},\n\nVeuillez trouver ci-joint le récapitulatif de vos congés, avec vos soldes et votre historique. Merci de signaler toute erreur aux RH.\n\nCordialement,\nRH")),
        "es" => (format!("Resumen de permisos de {full_name}"), format!("Hola {first}:\n\nLe adjuntamos el resumen de sus permisos, con sus saldos y su historial. Avise a Recursos Humanos si ve algún error.\n\nUn saludo,\nRR. HH.")),
        "de" => (format!("Urlaubsübersicht für {full_name}"), format!("Guten Tag {first},\n\nim Anhang finden Sie Ihre Urlaubsübersicht mit Kontostand und Verlauf. Bitte melden Sie sich bei der Personalabteilung, falls etwas nicht stimmt.\n\nMit freundlichen Grüßen\nPersonalabteilung")),
        _ => (format!("Leave summary for {full_name}"), format!("Dear {first},\n\nAttached is your leave summary, with your balances and leave history. Please tell HR if anything looks wrong.\n\nKind regards,\nHR")),
    };
    Cover { subject, message }
}

#[derive(Serialize, Debug)]
pub struct Sample { pub subject: String, pub email: String, pub sms: String }

/// What the person receives when leave is approved, with made-up dates.
pub fn sample(conn: &Connection, employee_id: &str) -> Result<Sample, String> {
    let (full_name, code): (String, String) = conn.query_row("SELECT full_name, language FROM employees WHERE id = ?1 AND deleted_at IS NULL", params![employee_id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|_| "Employee not found".to_string())?;
    let start = chrono::Utc::now().date_naive() + chrono::Duration::days(14);
    let day = |n: i64| date(&code, &(start + chrono::Duration::days(n)).to_string());
    let vars = vec![
        ("employee_name", full_name), ("reference", "LV-0000".to_string()), ("leave_type", leave_type(&code, "Annual")),
        ("start_date", day(0)), ("end_date", day(4)), ("reporting_date", day(7)), ("days", "5".to_string()),
        ("company", crate::messaging::setting(conn, "org_name")),
    ];
    let (subject, body) = crate::email::template_text(conn, "Leave Approved", &code)?;
    let sms_text = crate::messaging::sms_text(conn, "Leave Approved", &code).unwrap_or_default();
    Ok(Sample { subject: crate::email::render(&subject, &vars, false), email: if crate::email::looks_like_html(&body) { crate::email::strip_tags(&crate::email::render_body(&body, &vars)) } else { crate::email::render(&body, &vars, false) }, sms: crate::email::render(&sms_text, &vars, false) })
}
