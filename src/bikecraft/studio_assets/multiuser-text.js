const strings = {
  en: {
    partsHelp: "Reuse built-in parts and parts from this server.", partsIntro: "The server-wide parts library is available to all signed-in users. Administrators can add parts.",
    partsScope: "Server library", partSaved: "Part saved to the server library.",
    language: "Language", account: "Account", username: "Username", password: "Password", signin: "Sign in",
    signout: "Sign out", reset: "Reset password", resetCode: "One-time reset code", newPassword: "New password",
    currentPassword: "Current password", changePassword: "Change password", studio: "Open Studio",
    mcp: "Personal MCP token", mcpHelp: "A new token replaces the previous one and expires after 90 days.",
    generate: "Generate token", revoke: "Revoke token", manage: "Manage users", create: "Create user",
    admin: "Administrator", enable: "Enable", disable: "Disable", issueReset: "Issue reset code",
    generated: "Your code", generatedHelp: "Copy it now and store or deliver it privately.",
    close: "Close", saved: "Saved.", privacy: "Self-hosted privacy and data",
    privacyData: "This server stores accounts, password verifiers, sessions, project revisions, CAD files and rider profiles for multiple people. The session cookie expires after 12 hours. The server-wide parts library is visible to signed-in users.",
    privacyDuty: "Named sharing gives recipients access to the project’s full revision history, including rider measurements saved in those revisions. The operator controls disk and backup access, retention, and privacy requests. Ask the operator before adding another person’s measurements.",
    signInAgain: "Your session ended. Sign in again.", invalid: "Check the submitted values and try again.",
    forbidden: "You do not have permission for this action.", credentials: "The credentials are invalid or expired.",
    rate: "Too many attempts. Wait a minute and try again.", conflict: "The data changed or the operation conflicts with an existing item. Reload and retry.",
    missing: "The item was not found.", unavailable: "The server is unavailable. Try again.",
    share: "Manage sharing", read: "Read only", edit: "Can edit", remove: "Remove access", grant: "Update access",
    shareHistory: "Recipients can access every revision, including rider measurements stored in the project.",
    saveCopy: "Save as private copy", owner: "Owner", profileSave: "Save to my account", profileLoad: "Use my saved profile",
    profileClear: "Remove my saved profile", profileEmpty: "There is no saved profile for this account.",
  },
  it: {
    partsHelp: "Riusa parti incluse e parti della libreria di questo server.", partsIntro: "La libreria del server è disponibile a tutti gli utenti autenticati. Gli amministratori possono aggiungere parti.",
    partsScope: "Libreria del server", partSaved: "Parte salvata nella libreria del server.",
    language: "Lingua", account: "Account", username: "Nome utente", password: "Password", signin: "Accedi",
    signout: "Esci", reset: "Reimposta password", resetCode: "Codice di ripristino monouso", newPassword: "Nuova password",
    currentPassword: "Password attuale", changePassword: "Cambia password", studio: "Apri Studio",
    mcp: "Token MCP personale", mcpHelp: "Un nuovo token sostituisce il precedente e scade dopo 90 giorni.",
    generate: "Genera token", revoke: "Revoca token", manage: "Gestisci utenti", create: "Crea utente",
    admin: "Amministratore", enable: "Abilita", disable: "Disabilita", issueReset: "Genera codice di ripristino",
    generated: "Il tuo codice", generatedHelp: "Copialo ora e conservalo o consegnalo in privato.",
    close: "Chiudi", saved: "Salvato.", privacy: "Privacy e dati Self-hosted",
    privacyData: "Il server conserva account, verificatori delle password, sessioni, revisioni, file CAD e profili del ciclista di più persone. Il cookie di sessione scade dopo 12 ore. La libreria ricambi è visibile agli utenti autenticati.",
    privacyDuty: "La condivisione nominativa dà accesso a tutte le revisioni, comprese le misure del ciclista che vi sono salvate. Il gestore regola l’accesso al disco e ai backup, la conservazione e le richieste privacy. Contattalo prima di aggiungere misure di altre persone.",
    signInAgain: "La sessione è terminata. Accedi di nuovo.", invalid: "Controlla i valori inseriti e riprova.",
    forbidden: "Non hai il permesso di eseguire questa azione.", credentials: "Le credenziali non sono valide o sono scadute.",
    rate: "Troppi tentativi. Attendi un minuto e riprova.", conflict: "I dati sono cambiati o l’operazione è in conflitto con un elemento esistente. Ricarica e riprova.",
    missing: "Elemento non trovato.", unavailable: "Server non disponibile. Riprova.",
    share: "Gestisci condivisione", read: "Sola lettura", edit: "Può modificare", remove: "Rimuovi accesso", grant: "Aggiorna accesso",
    shareHistory: "I destinatari possono aprire tutte le revisioni, incluse le misure del ciclista salvate nel progetto.",
    saveCopy: "Salva come copia privata", owner: "Proprietario", profileSave: "Salva nel mio account", profileLoad: "Usa il mio profilo salvato",
    profileClear: "Rimuovi il mio profilo salvato", profileEmpty: "Nessun profilo salvato per questo account.",
  },
  de: {
    partsHelp: "Verwende mitgelieferte Teile und Teile von diesem Server.", partsIntro: "Alle angemeldeten Benutzer können die Teilebibliothek des Servers nutzen. Administratoren können Teile hinzufügen.",
    partsScope: "Serverbibliothek", partSaved: "Teil in der Serverbibliothek gespeichert.",
    language: "Sprache", account: "Konto", username: "Benutzername", password: "Passwort", signin: "Anmelden",
    signout: "Abmelden", reset: "Passwort zurücksetzen", resetCode: "Einmaliger Rücksetzcode", newPassword: "Neues Passwort",
    currentPassword: "Aktuelles Passwort", changePassword: "Passwort ändern", studio: "Studio öffnen",
    mcp: "Persönlicher MCP-Token", mcpHelp: "Ein neuer Token ersetzt den bisherigen und läuft nach 90 Tagen ab.",
    generate: "Token erstellen", revoke: "Token widerrufen", manage: "Benutzer verwalten", create: "Benutzer anlegen",
    admin: "Administrator", enable: "Aktivieren", disable: "Deaktivieren", issueReset: "Rücksetzcode ausstellen",
    generated: "Dein Code", generatedHelp: "Kopiere den Code jetzt und bewahre ihn sicher auf oder gib ihn vertraulich weiter.",
    close: "Schließen", saved: "Gespeichert.", privacy: "Datenschutz und Daten im Eigenbetrieb",
    privacyData: "Dieser Server speichert Konten, Passwort-Prüfwerte, Sitzungen, Projektversionen, CAD-Dateien und Fahrerprofile mehrerer Personen. Das Sitzungscookie läuft nach 12 Stunden ab. Angemeldete Benutzer können die gemeinsame Teilebibliothek sehen.",
    privacyDuty: "Bei einer gezielten Freigabe erhalten Empfänger Zugriff auf alle Versionen einschließlich der darin gespeicherten Körpermaße. Der Betreiber regelt Zugriff, Aufbewahrung, Sicherungen und Datenschutzanfragen. Frag ihn, bevor du Maße anderer Personen hinterlegst.",
    signInAgain: "Die Sitzung ist beendet. Melde dich erneut an.", invalid: "Prüfe die Eingaben und versuche es erneut.",
    forbidden: "Dir fehlt die Berechtigung für diese Aktion.", credentials: "Die Zugangsdaten sind ungültig oder abgelaufen.",
    rate: "Zu viele Versuche. Warte eine Minute und versuche es erneut.", conflict: "Die Daten wurden geändert oder es besteht ein Konflikt. Lade die Seite neu und versuche es erneut.",
    missing: "Das Element wurde nicht gefunden.", unavailable: "Der Server ist nicht verfügbar. Versuche es erneut.",
    share: "Freigabe verwalten", read: "Nur lesen", edit: "Bearbeiten", remove: "Zugriff entfernen", grant: "Zugriff aktualisieren",
    shareHistory: "Empfänger können alle Versionen und die darin gespeicherten Körpermaße abrufen.",
    saveCopy: "Als private Kopie speichern", owner: "Eigentümer", profileSave: "In meinem Konto speichern", profileLoad: "Mein gespeichertes Profil verwenden",
    profileClear: "Mein gespeichertes Profil löschen", profileEmpty: "Für dieses Konto ist kein Profil gespeichert.",
  },
  es: {
    partsHelp: "Reutiliza las piezas incluidas y las de este servidor.", partsIntro: "La biblioteca del servidor está disponible para todos los usuarios autenticados. Los administradores pueden añadir piezas.",
    partsScope: "Biblioteca del servidor", partSaved: "Pieza guardada en la biblioteca del servidor.",
    language: "Idioma", account: "Cuenta", username: "Usuario", password: "Contraseña", signin: "Iniciar sesión",
    signout: "Cerrar sesión", reset: "Restablecer contraseña", resetCode: "Código de restablecimiento de un solo uso", newPassword: "Nueva contraseña",
    currentPassword: "Contraseña actual", changePassword: "Cambiar contraseña", studio: "Abrir Studio",
    mcp: "Token MCP personal", mcpHelp: "Un token nuevo sustituye al anterior y caduca a los 90 días.",
    generate: "Generar token", revoke: "Revocar token", manage: "Gestionar usuarios", create: "Crear usuario",
    admin: "Administrador", enable: "Activar", disable: "Desactivar", issueReset: "Emitir código de restablecimiento",
    generated: "Tu código", generatedHelp: "Cópialo ahora y guárdalo o entrégalo en privado.",
    close: "Cerrar", saved: "Guardado.", privacy: "Privacidad y datos del servidor propio",
    privacyData: "El servidor conserva cuentas, verificadores de contraseñas, sesiones, revisiones, archivos CAD y perfiles de ciclistas de varias personas. La cookie de sesión caduca a las 12 horas. La biblioteca compartida de piezas es visible para usuarios autenticados.",
    privacyDuty: "Al compartir con usuarios concretos, tendrán acceso a todas las revisiones, incluidas las medidas guardadas. El responsable gestiona el acceso, la conservación, las copias y las solicitudes de privacidad. Consúltale antes de añadir las medidas de otra persona.",
    signInAgain: "Tu sesión terminó. Vuelve a iniciar sesión.", invalid: "Revisa los valores e inténtalo de nuevo.",
    forbidden: "No tienes permiso para esta acción.", credentials: "Las credenciales no son válidas o han caducado.",
    rate: "Demasiados intentos. Espera un minuto e inténtalo de nuevo.", conflict: "Los datos cambiaron o hay un conflicto. Recarga e inténtalo de nuevo.",
    missing: "No se encontró el elemento.", unavailable: "El servidor no está disponible. Inténtalo de nuevo.",
    share: "Gestionar acceso", read: "Solo lectura", edit: "Puede editar", remove: "Retirar acceso", grant: "Actualizar acceso",
    shareHistory: "Los destinatarios podrán abrir todas las revisiones, incluidas las medidas del ciclista guardadas en el proyecto.",
    saveCopy: "Guardar como copia privada", owner: "Propietario", profileSave: "Guardar en mi cuenta", profileLoad: "Usar mi perfil guardado",
    profileClear: "Eliminar mi perfil guardado", profileEmpty: "Esta cuenta no tiene un perfil guardado.",
  },
  fr: {
    partsHelp: "Réutilisez les pièces incluses et celles de ce serveur.", partsIntro: "La bibliothèque de pièces du serveur est accessible à tous les utilisateurs connectés. Les administrateurs peuvent ajouter des pièces.",
    partsScope: "Bibliothèque du serveur", partSaved: "Pièce enregistrée dans la bibliothèque du serveur.",
    language: "Langue", account: "Compte", username: "Nom d’utilisateur", password: "Mot de passe", signin: "Se connecter",
    signout: "Se déconnecter", reset: "Réinitialiser le mot de passe", resetCode: "Code de réinitialisation à usage unique", newPassword: "Nouveau mot de passe",
    currentPassword: "Mot de passe actuel", changePassword: "Changer le mot de passe", studio: "Ouvrir Studio",
    mcp: "Jeton MCP personnel", mcpHelp: "Un nouveau jeton remplace l’ancien et expire au bout de 90 jours.",
    generate: "Générer un jeton", revoke: "Révoquer le jeton", manage: "Gérer les utilisateurs", create: "Créer un utilisateur",
    admin: "Administrateur", enable: "Activer", disable: "Désactiver", issueReset: "Émettre un code de réinitialisation",
    generated: "Votre code", generatedHelp: "Copiez-le maintenant et conservez-le ou transmettez-le en privé.",
    close: "Fermer", saved: "Enregistré.", privacy: "Confidentialité et données de l’instance auto-hébergée",
    privacyData: "Ce serveur conserve les comptes, les vérificateurs de mots de passe, les sessions, les révisions, les fichiers CAO et les profils de cyclistes de plusieurs personnes. Le cookie de session expire au bout de 12 heures. La bibliothèque de pièces est visible aux utilisateurs connectés.",
    privacyDuty: "Le partage nominatif donne accès à toutes les révisions, y compris les mensurations enregistrées. L’exploitant gère l’accès, les sauvegardes, la conservation et les demandes de confidentialité. Consultez-le avant d’ajouter les mensurations d’une autre personne.",
    signInAgain: "Votre session est terminée. Reconnectez-vous.", invalid: "Vérifiez les valeurs saisies et réessayez.",
    forbidden: "Vous n’avez pas l’autorisation requise.", credentials: "Les identifiants sont invalides ou expirés.",
    rate: "Trop de tentatives. Attendez une minute et réessayez.", conflict: "Les données ont changé ou il existe un conflit. Rechargez la page et réessayez.",
    missing: "L’élément est introuvable.", unavailable: "Le serveur est indisponible. Réessayez.",
    share: "Gérer le partage", read: "Lecture seule", edit: "Peut modifier", remove: "Retirer l’accès", grant: "Mettre à jour l’accès",
    shareHistory: "Les destinataires peuvent consulter toutes les révisions, y compris les mensurations enregistrées dans le projet.",
    saveCopy: "Enregistrer une copie privée", owner: "Propriétaire", profileSave: "Enregistrer dans mon compte", profileLoad: "Utiliser mon profil enregistré",
    profileClear: "Supprimer mon profil enregistré", profileEmpty: "Ce compte ne possède aucun profil enregistré.",
  },
  pt: {
    partsHelp: "Reutilize as peças incluídas e as deste servidor.", partsIntro: "A biblioteca de peças do servidor está disponível a todos os utilizadores autenticados. Os administradores podem adicionar peças.",
    partsScope: "Biblioteca do servidor", partSaved: "Peça guardada na biblioteca do servidor.",
    language: "Idioma", account: "Conta", username: "Nome de utilizador", password: "Palavra-passe", signin: "Iniciar sessão",
    signout: "Terminar sessão", reset: "Redefinir palavra-passe", resetCode: "Código de redefinição de utilização única", newPassword: "Nova palavra-passe",
    currentPassword: "Palavra-passe atual", changePassword: "Alterar palavra-passe", studio: "Abrir o Studio",
    mcp: "Token MCP pessoal", mcpHelp: "Um novo token substitui o anterior e expira após 90 dias.",
    generate: "Gerar token", revoke: "Revogar token", manage: "Gerir utilizadores", create: "Criar utilizador",
    admin: "Administrador", enable: "Ativar", disable: "Desativar", issueReset: "Emitir código de redefinição",
    generated: "O seu código", generatedHelp: "Copie-o agora e guarde-o ou entregue-o em privado.",
    close: "Fechar", saved: "Guardado.", privacy: "Privacidade e dados da instalação alojada localmente",
    privacyData: "Este servidor guarda contas, verificadores de palavras-passe, sessões, revisões, ficheiros CAD e perfis de ciclistas de várias pessoas. O cookie de sessão expira após 12 horas. A biblioteca partilhada de peças é visível aos utilizadores autenticados.",
    privacyDuty: "A partilha nominativa dá acesso a todas as revisões, incluindo as medidas nelas guardadas. O operador gere o acesso, as cópias de segurança, a conservação e os pedidos de privacidade. Consulte-o antes de adicionar medidas de outra pessoa.",
    signInAgain: "A sessão terminou. Volte a iniciar sessão.", invalid: "Verifique os valores e tente novamente.",
    forbidden: "Não tem permissão para esta ação.", credentials: "As credenciais são inválidas ou expiraram.",
    rate: "Demasiadas tentativas. Aguarde um minuto e tente novamente.", conflict: "Os dados mudaram ou existe um conflito. Recarregue e tente novamente.",
    missing: "O elemento não foi encontrado.", unavailable: "O servidor está indisponível. Tente novamente.",
    share: "Gerir partilha", read: "Só de leitura", edit: "Pode editar", remove: "Retirar acesso", grant: "Atualizar acesso",
    shareHistory: "Os destinatários podem consultar todas as revisões, incluindo as medidas do ciclista guardadas no projeto.",
    saveCopy: "Guardar como cópia privada", owner: "Proprietário", profileSave: "Guardar na minha conta", profileLoad: "Usar o meu perfil guardado",
    profileClear: "Remover o meu perfil guardado", profileEmpty: "Esta conta não tem um perfil guardado.",
  },
};

export function copy(language, key) {
  return (strings[language] || strings.en)[key] || strings.en[key];
}

export function locale() {
  let selected;
  try {
    selected = JSON.parse(localStorage.getItem("bikecraft:preferences:v1"))?.ui_language
      || localStorage.getItem("bikecraft:account-language");
  } catch {}
  return [selected, ...navigator.languages.map(value => value.split("-")[0])].find(value => Object.hasOwn(strings, value)) || "en";
}

const errors = {
  multi_signin: "signInAgain", multi_invalid: "invalid", multi_forbidden: "forbidden",
  multi_credentials: "credentials", multi_rate: "rate", multi_conflict: "conflict",
  multi_missing: "missing", multi_unavailable: "unavailable",
};

export function errorKey(code) {
  return errors[code];
}

export async function request(path, payload, account) {
  const headers = {};
  if (account) headers["X-BikeCraft-Account"] = account;
  if (payload !== undefined) {
    headers["X-BikeCraft-Intent"] = "studio";
    headers["Content-Type"] = "application/json";
  }
  const response = await fetch(path, {headers, method:payload === undefined ? "GET" : "POST", body:JSON.stringify(payload)});
  const result = await response.json();
  if (!response.ok) throw Object.assign(new Error(), {status:response.status, copy:errorKey(result.code)});
  return result;
}
