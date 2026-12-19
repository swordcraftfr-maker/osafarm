# OsaFarm — contexte de projet ChatGPT

Depot public : https://github.com/swordcraftfr-maker/osafarm
Cible : Windows 10/11, Rust 2021, eframe/egui 0.29, windows-sys 0.59.
Objectif : prototype externe de reconnaissance visuelle et aide au choix des combats sur serveur autorisant l'automatisation, classe Osamodas.

## Etat v0.3
Selection de fenetre, capture GDI, apercu, test manuel PostMessage ou clic physique dans une VM, statistiques et groupes saisis manuellement, sauvegarde JSON, echantillon DofusDB.
La v0.2.1 compilait selon le retour utilisateur. La v0.3 n'a pas ete compilee sous Windows. PostMessage ne fonctionne pas sur le client teste. La VM reste a configurer.

## Priorites
1. Verifier compilation et tests Windows.
2. Fiabiliser capture et diagnostic de fenetre.
3. Ameliorer interface et ajouter calibration visuelle.
4. OCR des PV, PA, PM, XP, niveaux et groupes ; afficher confiance et donnees inconnues.
5. Bestiaire local versionne, verifier les differences du serveur.
6. Historique de progression, estimation XP/minute et risque incluant renforts.
7. Navigation et combat seulement apres validation des observations et autorisation du serveur.

## Regles
Ne pas modifier le client, injecter de DLL, lire sa memoire ni intercepter le reseau. Ne pas promettre de clic arriere-plan universel. Ne jamais inventer un test reussi. Conserver Lancer.cmd, documenter les changements, ignorer donnees locales et secrets. Travailler uniquement sur swordcraftfr-maker/osafarm.
