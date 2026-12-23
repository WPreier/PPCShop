-- Rückwärtsskript zu 0024. Nur zulässig, solange kein Ticket gesendet und keine
-- Rückmeldung empfangen ist. Die Rolle ppc_ticket bleibt, sie gilt für die ganze Instanz.
DO $$ BEGIN
  IF EXISTS (SELECT FROM aufgabe.ticket WHERE gesendet IS NOT NULL)
     OR EXISTS (SELECT FROM aufgabe.ticket_meldung) THEN
    RAISE EXCEPTION 'Tickets oder Rückmeldungen vorhanden: Rückbau von 0024 verweigert';
  END IF;
END $$;
DROP TABLE aufgabe.ticket_nonce, aufgabe.ticket_meldung, aufgabe.ticket;
REVOKE USAGE ON SCHEMA aufgabe FROM ppc_ticket;
