use rusqlite_migration::{Migrations, M};

pub fn get_migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(r#"
            -- Core tables
            CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE users (id TEXT PRIMARY KEY, email TEXT UNIQUE NOT NULL, password_hash TEXT NOT NULL, full_name TEXT NOT NULL, role TEXT NOT NULL, avatar TEXT, active INTEGER DEFAULT 1, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE devices (id TEXT PRIMARY KEY, name TEXT NOT NULL, last_seen TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE locations (id TEXT PRIMARY KEY, name TEXT NOT NULL, region TEXT, working_week TEXT NOT NULL DEFAULT 'Mon-Fri', active INTEGER DEFAULT 1, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            
            -- Updated Employees Table
            CREATE TABLE employees (
                id TEXT PRIMARY KEY, employee_id TEXT UNIQUE NOT NULL, full_name TEXT NOT NULL, 
                gender TEXT, terms_of_employment TEXT, 
                location_id TEXT REFERENCES locations(id), department TEXT, designation TEXT, joining_date TEXT, status TEXT NOT NULL DEFAULT 'Active', 
                created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1
            );
            
            CREATE TABLE leave_types (id TEXT PRIMARY KEY, name TEXT NOT NULL, entitlement REAL, accrual TEXT, proration TEXT, carry_forward INTEGER DEFAULT 0, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE policy_rules (id TEXT PRIMARY KEY, leave_type_id TEXT REFERENCES leave_types(id), notice_days INTEGER, max_consecutive_days INTEGER, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE holidays (id TEXT PRIMARY KEY, name TEXT NOT NULL, date TEXT NOT NULL, location_scope TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE intake_items (id TEXT PRIMARY KEY, first_name TEXT, middle_name TEXT, last_name TEXT, employee_id TEXT, location_id TEXT, designation TEXT, leave_type_id TEXT, reason TEXT, expected_days REAL, received_via TEXT, received_date TEXT, status TEXT NOT NULL DEFAULT 'Received', created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE applications (id TEXT PRIMARY KEY, reference TEXT UNIQUE NOT NULL, employee_id TEXT REFERENCES employees(id), leave_type_id TEXT REFERENCES leave_types(id), start_date TEXT, end_date TEXT, reporting_date TEXT, days_deducted REAL, status TEXT NOT NULL DEFAULT 'Draft', created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE ledger_entries (id TEXT PRIMARY KEY, employee_id TEXT REFERENCES employees(id), leave_type_id TEXT REFERENCES leave_types(id), amount REAL NOT NULL, reason TEXT NOT NULL, transaction_date TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE absences (id TEXT PRIMARY KEY, employee_id TEXT REFERENCES employees(id), start_date TEXT, end_date TEXT, status TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE attachments (id TEXT PRIMARY KEY, application_id TEXT REFERENCES applications(id), file_name TEXT, file_hash TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE comments (id TEXT PRIMARY KEY, application_id TEXT REFERENCES applications(id), user_id TEXT REFERENCES users(id), body TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE email_queue (id TEXT PRIMARY KEY, "to" TEXT NOT NULL, subject TEXT, body TEXT, status TEXT DEFAULT 'queued', idempotency_key TEXT UNIQUE, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE email_templates (id TEXT PRIMARY KEY, name TEXT NOT NULL, subject TEXT, body_text TEXT, body_html TEXT, active INTEGER DEFAULT 1, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE email_log (id TEXT PRIMARY KEY, queue_id TEXT REFERENCES email_queue(id), smtp_response TEXT, sent_at TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE scheduled_emails (id TEXT PRIMARY KEY, cron TEXT, template_id TEXT REFERENCES email_templates(id), active INTEGER DEFAULT 1, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE outbox (id TEXT PRIMARY KEY, entity TEXT NOT NULL, entity_id TEXT NOT NULL, operation TEXT NOT NULL, payload TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE sync_conflicts (id TEXT PRIMARY KEY, entity TEXT NOT NULL, entity_id TEXT NOT NULL, resolution TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);
            CREATE TABLE audit_log (id TEXT PRIMARY KEY, user_id TEXT, action TEXT NOT NULL, entity TEXT, entity_id TEXT, details TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, device_id TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1);

            CREATE TRIGGER block_audit_update BEFORE UPDATE ON audit_log BEGIN SELECT RAISE(FAIL, 'audit_log is append-only: UPDATE prohibited'); END;
            CREATE TRIGGER block_audit_delete BEFORE DELETE ON audit_log BEGIN SELECT RAISE(FAIL, 'audit_log is append-only: DELETE prohibited'); END;
            
            -- Default Settings
            INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES 
            ('default_annual', '28', datetime('now'), datetime('now'), 'local'),
            ('default_sick', '14', datetime('now'), datetime('now'), 'local'),
            ('working_hours', '08:00 - 17:00', datetime('now'), datetime('now'), 'local');
        "#),
        // v2: employees get an email address so notifications can actually be delivered
        M::up("ALTER TABLE employees ADD COLUMN email TEXT;"),
        // v3: holidays can be provisional (moon sighting), know where they came from and carry a stable code
        M::up(r#"
            ALTER TABLE holidays ADD COLUMN provisional INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE holidays ADD COLUMN source TEXT NOT NULL DEFAULT 'manual';
            ALTER TABLE holidays ADD COLUMN code TEXT;
            UPDATE holidays SET provisional = 1 WHERE name LIKE '%(provisional)%';
            UPDATE holidays SET name = trim(replace(name, '(provisional)', ''));
            UPDATE holidays SET source = 'generated';
            UPDATE holidays SET code = CASE
                WHEN name = 'New Year''s Day' THEN 'TZ-NEWYEAR-' || substr(date, 1, 4)
                WHEN name = 'Zanzibar Revolution Day' THEN 'TZ-REVOLUTION-' || substr(date, 1, 4)
                WHEN name = 'Good Friday' THEN 'TZ-GOODFRIDAY-' || substr(date, 1, 4)
                WHEN name = 'Easter Monday' THEN 'TZ-EASTERMON-' || substr(date, 1, 4)
                WHEN name = 'Karume Day' THEN 'TZ-KARUME-' || substr(date, 1, 4)
                WHEN name = 'Union Day' THEN 'TZ-UNION-' || substr(date, 1, 4)
                WHEN name = 'Workers'' Day' THEN 'TZ-WORKERS-' || substr(date, 1, 4)
                WHEN name = 'Saba Saba Day' THEN 'TZ-SABASABA-' || substr(date, 1, 4)
                WHEN name = 'Nane Nane (Farmers'' Day)' THEN 'TZ-NANENANE-' || substr(date, 1, 4)
                WHEN name = 'Nyerere Day' THEN 'TZ-NYERERE-' || substr(date, 1, 4)
                WHEN name = 'Independence Day' THEN 'TZ-INDEPENDENCE-' || substr(date, 1, 4)
                WHEN name = 'Christmas Day' THEN 'TZ-CHRISTMAS-' || substr(date, 1, 4)
                WHEN name = 'Boxing Day' THEN 'TZ-BOXING-' || substr(date, 1, 4)
                WHEN name = 'Eid al-Fitr' AND substr(date, 1, 4) = '2026' THEN 'TZ-EIDFITR1-H1447'
                WHEN name = 'Eid al-Fitr Holiday' AND substr(date, 1, 4) = '2026' THEN 'TZ-EIDFITR2-H1447'
                WHEN name = 'Eid al-Adha' AND substr(date, 1, 4) = '2026' THEN 'TZ-EIDADHA-H1447'
                WHEN name = 'Maulid Day' AND substr(date, 1, 4) = '2026' THEN 'TZ-MAULID-H1448'
                ELSE NULL END;
            CREATE UNIQUE INDEX idx_holidays_code ON holidays(code) WHERE code IS NOT NULL AND deleted_at IS NULL;
        "#),
        // v4: carry-forward rules for leave accrual
        M::up(r#"
            ALTER TABLE leave_types ADD COLUMN carry_cap REAL;
            ALTER TABLE leave_types ADD COLUMN carry_expiry_months INTEGER;
        "#),
        // v5: sign-in protection now; HR profile, recovery, messaging and form intake for later milestones.
        // Organisation details (logo, licence number, ...) are rows in `settings`, so they need no columns.
        M::up(r#"
            ALTER TABLE users ADD COLUMN failed_logins INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE users ADD COLUMN locked_until TEXT;
            ALTER TABLE users ADD COLUMN personal_email TEXT;
            ALTER TABLE users ADD COLUMN phone TEXT;
            ALTER TABLE users ADD COLUMN address TEXT;
            ALTER TABLE users ADD COLUMN position TEXT;
            ALTER TABLE users ADD COLUMN recovery_email TEXT;
            ALTER TABLE users ADD COLUMN recovery_verified_at TEXT;
            ALTER TABLE users ADD COLUMN security_question TEXT;
            ALTER TABLE users ADD COLUMN security_answer_hash TEXT;
            ALTER TABLE users ADD COLUMN recovery_code_hash TEXT;
            ALTER TABLE users ADD COLUMN google_sub TEXT;
            ALTER TABLE users ADD COLUMN terms_version TEXT;
            ALTER TABLE users ADD COLUMN terms_accepted_at TEXT;
            CREATE UNIQUE INDEX idx_users_google_sub ON users(google_sub) WHERE google_sub IS NOT NULL;
            ALTER TABLE employees ADD COLUMN phone TEXT;

            CREATE TABLE session_actor (id INTEGER PRIMARY KEY CHECK (id = 1), user_id TEXT NOT NULL);
            CREATE TABLE password_history (id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, password_hash TEXT NOT NULL, created_at TEXT NOT NULL);
            CREATE TABLE recovery_codes (id TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE, purpose TEXT NOT NULL, code_hash TEXT NOT NULL, expires_at TEXT NOT NULL, attempts INTEGER NOT NULL DEFAULT 0, used_at TEXT, created_at TEXT NOT NULL);
            CREATE TABLE messages (id TEXT PRIMARY KEY, channel TEXT NOT NULL CHECK (channel IN ('email', 'sms')), employee_id TEXT REFERENCES employees(id), recipient TEXT NOT NULL, subject TEXT, body TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'queued', provider_id TEXT, idempotency_key TEXT UNIQUE, error TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
            CREATE TABLE form_responses (id TEXT PRIMARY KEY, form_id TEXT NOT NULL, response_id TEXT NOT NULL, intake_id TEXT REFERENCES intake_items(id), employee_id TEXT REFERENCES employees(id), payload TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'new', submitted_at TEXT, created_at TEXT NOT NULL, UNIQUE (form_id, response_id));

            -- repair: people logged through Intake who already have a live application were left 'Pending' and never accrued
            UPDATE employees SET status = 'Active' WHERE status = 'Pending' AND id IN
                (SELECT employee_id FROM applications WHERE status NOT IN ('Rejected', 'Cancelled', 'Draft') AND deleted_at IS NULL);
        "#),
        // v6: a photo for each employee
        M::up("ALTER TABLE employees ADD COLUMN photo TEXT;"),
        // v7: SMS batches, leave dates and warnings on inbox items, the linked Google address
        M::up(r#"
            ALTER TABLE messages ADD COLUMN batch_key TEXT;
            ALTER TABLE messages ADD COLUMN sender TEXT;
            CREATE INDEX idx_messages_batch ON messages(batch_key);
            ALTER TABLE intake_items ADD COLUMN start_date TEXT;
            ALTER TABLE intake_items ADD COLUMN end_date TEXT;
            ALTER TABLE intake_items ADD COLUMN note TEXT;
            ALTER TABLE users ADD COLUMN google_email TEXT;
        "#),
        // 8: columns an import file had that Likizo has no field for, as JSON
        M::up("ALTER TABLE employees ADD COLUMN extra TEXT;"),
        // 9: leave mail and what became of it; which application closed each intake item
        M::up(r#"
            ALTER TABLE intake_items ADD COLUMN application_id TEXT REFERENCES applications(id);
            CREATE TABLE received_mail (message_key TEXT PRIMARY KEY, employee_id TEXT REFERENCES employees(id), from_address TEXT NOT NULL,
                from_name TEXT, subject TEXT, received_at TEXT, intake_id TEXT REFERENCES intake_items(id), handled_at TEXT, created_at TEXT NOT NULL);

            -- clear items that were already registered but never ticked off in the inbox
            UPDATE intake_items SET status = 'Registered', application_id = (
                SELECT a.id FROM applications a JOIN employees e ON e.id = a.employee_id
                WHERE e.employee_id = intake_items.employee_id AND a.leave_type_id = intake_items.leave_type_id
                  AND a.created_at >= intake_items.created_at AND a.deleted_at IS NULL
                  AND a.status NOT IN ('Rejected', 'Cancelled', 'Draft') AND a.reference NOT LIKE 'LV-HIST-%'
                ORDER BY a.created_at LIMIT 1)
            WHERE status = 'Received' AND EXISTS (
                SELECT 1 FROM applications a JOIN employees e ON e.id = a.employee_id
                WHERE e.employee_id = intake_items.employee_id AND a.leave_type_id = intake_items.leave_type_id
                  AND a.created_at >= intake_items.created_at AND a.deleted_at IS NULL
                  AND a.status NOT IN ('Rejected', 'Cancelled', 'Draft') AND a.reference NOT LIKE 'LV-HIST-%');
        "#),
        // 10: evidence kept on an employee's file
        M::up(r#"
            CREATE TABLE documents (id TEXT PRIMARY KEY, employee_id TEXT NOT NULL REFERENCES employees(id), application_id TEXT REFERENCES applications(id),
                name TEXT NOT NULL, kind TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', source TEXT NOT NULL, size INTEGER NOT NULL, data BLOB NOT NULL, created_at TEXT NOT NULL);
            CREATE INDEX idx_documents_employee ON documents(employee_id);
        "#),
        // 11: the language each employee is written to in; the standard English wording now greets in English
        M::up(r#"
            ALTER TABLE employees ADD COLUMN language TEXT NOT NULL DEFAULT 'en';
            UPDATE email_templates SET body_text = 'Hello ' || substr(body_text, 8) WHERE body_text LIKE 'Habari {{employee_name}},%';
        "#),
        // 12: which SMS provider took each text, so its delivery can be followed after a switch
        M::up(r#"
            ALTER TABLE messages ADD COLUMN provider TEXT;
            UPDATE messages SET provider = 'wesend' WHERE channel = 'sms' AND provider_id IS NOT NULL;
        "#),
    ])
}
