-- Session liée à une clé d'appareil (spécification 5.3) : le rafraîchissement
-- réémet un jeton portant le même `cnf.jkt`.
SET LOCAL ROLE stardust_proprietaire;
ALTER TABLE plateforme.session ADD COLUMN jkt text REFERENCES plateforme.appareil (jkt);
RESET ROLE;
