# Changelog

## 0.13.4

- Build.cmd produit OsaFarm.exe pour Windows x64 sans console au lancement direct en Release.
- Profils, journal et recherche de Tesseract indépendants du chemin de compilation. Deux tests pour les dossiers de lancement.

## 0.13.3

- Invocation en angle de mur en mode Couleur seule. Deux fragments alignés sur des axes distincts peuvent confirmer une case entière et dégagée.
- Cinq tests supplémentaires couvrent les voisins partiels, les éléments bleus préexistants, les obstacles, les aplats de couleur et la vérification après clic.

## 0.13.2

- Clic au centre de PRÊT dès la première tentative après confirmation de sa position. F1 reste réservé au placement sans bouton encore reconnu.
- Fin des relances clavier sur grille persistante après détection du bouton. Contrôle du libellé, du grisé, des changements de centre et du passage au premier tour.
- Journalisation du centre du clic et distinction entre la transmission et le changement de phase.

## 0.13.1

- Détection des groupes de monstres de dos, ombragés ou partiellement masqués. Récupération du haut gauche pour les silhouettes alignées, dédoublonnage et priorité aux cibles dégagées.
- Engagement automatique et test manuel avec la méthode de clic sélectionnée. Affichage de la cible et journalisation de la méthode. Expiration du clic manuel après cinq secondes.
- Après un échec, priorité à un candidat éloigné du premier. Tests de détection à quatre résolutions et de sécurité des clics.

## 0.13.0

- Cinq rubriques et résumé des invocations sur le tableau de bord. Noms, priorités, objectifs par combat, estimation après clic, confirmation manuelle et compte restant.
- Sauvegarde locale de profils numérotés avec calibration de la barre et filtre de couleur. Chargement en pause après validation.
- Détection des nouvelles lignes horodatées de fin de combat, y compris les occurrences multiples dans la même minute. Localisation de la croix de victoire, nouvelle tentative bornée et vérification de la fermeture.
- Tests de profils, quotas, interface, changement de combat, chat et fermeture simulée. Horloge contrôlée dans les tests sensibles à la charge.

## 0.12.8

- Détection des couleurs d’invocation indépendante de la palette de terrain par défaut. L’ancien mode reste disponible.
- Pipette, réglage de la tolérance et affichage de la couleur isolée sur fond noir dans Combat.
- Six tests supplémentaires couvrent notamment les changements de luminosité, le décor bleu, une créature masquée et le passage de la teinte choisie au clic simulé.

## 0.12.7

- Invocation sur grille sombre ou terrain couvert par un dégradé de déplacement. Seconde analyse conditionnelle, avec confirmation par deux diagonales.
- Contrôle des grilles à luminosité mixte avant et après le clic. Le journal indique la méthode de détection et une seule cible finale.
- Cinq tests supplémentaires couvrent les zones claires et olive, les obstacles, les anciens aperçus et la transmission unique d’un clic simulé.

## 0.12.6

- Surcouche compacte à deux lignes. Maintenir Ctrl pour les commandes, les icônes et la calibration.
- Ajout du mode souris physique pour les clics de combat en VM, sur choix explicite. Les messages Windows restent le mode initial.
- Contrôle de la grille après ciblage et désarmement si le clic est refusé ou la case reste visible. Réarmement en combat depuis une session en pause.
- Six tests supplémentaires couvrent la surcouche, le choix du mode, les clics refusés, la pause et la vérification visuelle.

## 0.12.5

- Combat : état de session, configuration et diagnostic comparatif du terrain et de la grille sans clic, avec indication de la cible simulée.
- Invocation : prise en charge du zoom et des damiers de luminosité variable, conservation temporaire de la sélection pendant une animation, refus des références périmées ou redimensionnées.
- Sept tests supplémentaires. Cargo.lock est versionné pour reproduire les versions des dépendances.

- Diagnostic d’invocation : capture figée avec centres des losanges candidats, sans clic ni sélection automatique de sort. L’automatisation reste en pause.
- Invocation : sur un sol hors palette, le motif peut être confirmé par deux voisins sur des axes différents et par un changement de couleur cohérent dans le losange. Aucun changement à l’envoi du clic.
- Invocation : sur le dégradé vert, compare directement l’évolution des couleurs de la case entre les captures, même si la teinte initiale ne correspond pas à une palette. Cœur cohérent et deux voisins de grille exigés.
- Invocation : le vert de déplacement observé sur le sol olive est accepté avant le ciblage. Un aperçu déjà bleu reste exclu ; l’envoi du clic ne change pas.
- Invocation : recherche par ressemblance du losange et comparaison avant/après. Un sol hors palette est admissible si le cœur est homogène et si deux cases voisines ont une teinte de sol proche. Le bleu de placement et l’envoi du clic ne changent pas.
- Invocation : reconnaissance du bleu atténué et du sol olive mesurés dans une autre zone. Les contrôles de grille, de cœur libre et d’aperçu préexistant restent exigés ; la palette du placement ne change pas.
- Calibration : capture figée dans OsaFarm avec sélection de la barre par glisser et aperçu de la grille avant validation. Aucun clic ni touche envoyé au jeu pour cette méthode.
- Calibration : bouton dans Raccourcis, étapes numérotées et repère en jeu sur le premier coin posé.
- Invocations : liste modifiable dans Raccourcis, avec rang, emplacement et touche ; les flèches changent l’ordre sans modifier les raccourcis.
- Tour actif : intervalle minimal entre captures ramené à 125 ms et premier contrôle de l’aperçu dès 80 ms ; la limite de 900 ms et la validation des cases restent inchangées.
- Placement : quand F1 ne suffit pas et que PRÊT reste détecté, le deuxième essai clique au centre du bouton. Si le clavier n’est pas validé, le bouton détecté sert dès le premier essai. Trois envois maximum, aucun clic sur une grille seule.
- Fin de tour : un seul clic de secours après 1,2 s si FIN DE TOUR est resté actif. Aucune relance si le bouton disparaît ou si la phase change.
- Sorts d’invocation : la calibration sert de référence. Une icône nettement assombrie et désaturée est ignorée ; deux captures concordantes sont nécessaires pour passer le tour sur ce signal. Sans référence valide, les essais bornés restent utilisés.
- Fin de tour : après une tentative bornée pour chaque invocation configurée, un sort sans aperçu valide ne retient plus le tour. Sur deux captures actives, OsaFarm utilise le raccourci configuré ou clique sur FIN DE TOUR s’il n’est pas utilisable. Deux captures du bouton inactif réarment les sorts ; une disparition isolée du bouton ne répète pas le clic.
- Monstres hors combat : largeur minimale ramenée de 24/1280 à 18/1280 de la capture. Sur la capture réelle d’Incarnam, les silhouettes d’environ 40 px étaient toutes rejetées à 2559 px de large ; le rejeu en retient désormais 15. Les filtres de forme, de couleur et de stabilité restent inchangés.
- Invocation : reconnaissance du dégradé vert de déplacement, mesuré sur une capture réelle et retrouvé dans le journal avant le premier sort, en plus du sol clair. Les exclusions du centre occupé et de l’aperçu déjà bleu restent inchangées.
- Invocation : de petites irrégularités de sol au bord d’un losange ne suffisent plus à le rejeter. Le cœur doit rester entièrement libre, au moins 94 % du sol inspecté est exigé, et un aperçu déjà bleu dans l’image de référence ne déclenche jamais de clic. Le journal précise le taux de sol, les défauts au cœur, le bleu préalable et la couleur centrale.
- Invocation : détection d'un aperçu valide à partir de 180 ms, sans attendre systématiquement 800 ms. Sans cible confirmée, les captures suivantes sont évaluées jusqu'à 900 ms avant de passer au sort suivant ; le journal indique le délai et n'annonce pas une invocation réussie au seul envoi du clic.
- Placement : le journal sépare l'envoi F1, l'apparition d'un tour actif stable et un placement toujours visible après la troisième tentative. La cadence et le plafond existants sont conservés ; la transition visuelle ne prouve pas à elle seule que le jeu a traité la touche.
- Engagement : clic uniquement sur un candidat retrouvé sur deux captures de carte consécutives. Après 4 s sans combat détecté, un seul essai de secours sur un autre groupe stable ; arrêt si ce second clic n'est pas confirmé ou si l'envoi est refusé. Le journal distingue envoi, confirmation visuelle et expiration ; le compteur repart à zéro après un combat reconnu.
- Analyse des groupes : Z exige une capture qui confirme la carte hors combat, pas seulement une capture réussie. Une image grisée ou un résultat n'autorise pas l'envoi ; si la carte n'est plus confirmée pendant le maintien, la touche est relâchée sans redémarrer la demande.
- Combat, cases bleues d'invocation : `summon_target` journalise une ligne `INVOCATION SCAN` par tentative (nombre de composantes bleues, puis taille, position, aspect, remplissage et motif de rejet de chacune : largeur, aspect, remplissage, voisin absent, `free_diamond=false` avec le détail) ; la case occupée et les cases coupées au bord restent exclues sans masquer leurs voisines. Sans bouton ni losange orange, `placement_zone` reconnaît une grille bleue cohérente (deux voisins sur les axes de la grille, une bande ou une marque isolée ne suffit pas), et quand un sort a déjà été tenté sur un tour confirmé, l'invocation peut se terminer sur cette grille sans envoyer F1 ni lancer un autre sort.
- Combat, quatre corrections après le passage en arrière-plan. Monstres : le masque inclut la couronne ombrée et le centre du corps se vérifie sur neuf points, donc un œil clair ne fait plus rejeter une silhouette ; les silhouettes coupées au bord de la capture sont écartées, et le test reste actif pendant le combat, en visuel seulement (aucun clic en combat). Sorts : le tour est confirmé par deux captures « FIN DE TOUR » de la même phase ; sans case bleue valide, le bandeau l'indique et l'emplacement suivant est tenté à la capture suivante, sans clic à l'aveugle ; chaque combat repart du premier emplacement configuré. F1 : deux captures de placement suffisent et l'action n'attend plus quatre trames de carte après un écran noir ; trois tentatives au plus par combat, espacées d'au moins 750 ms, à la cadence cible de 250 ms. Groupes (Z) : une seule pression et un seul relâchement par demande, au destinataire initial ; plus de renvoi après un refus, une interruption ou pendant le combat.
- Arrière-plan : la session sélectionnée décide et agit même quand le jeu n'est plus au premier plan. La capture demande l'image client à la fenêtre (`PrintWindow`, abandon sur image noire) au lieu de relire le bureau qui la recouvre ; F1, les sorts et les clics partent par `PostMessage` vers la fenêtre cible, sans reprendre le focus. Le bandeau n'affiche qu'un motif de blocage à la fois (pause, capture en échec, non armé, pas en combat, placement ou tour instables…), journalisé seulement quand il change. Reste à confirmer en jeu sous Windows : image exploitable d'une fenêtre recouverte, et traitement réel des messages reçus.
- Clavier : le test devient un diagnostic facultatif. PRÊT, invocation, engagement et fin de tour ne l'attendent plus ; le destinataire est résolu au moment de l'envoi, et un échec s'affiche dans le bandeau.
- Validation clavier : le panneau est prioritaire sur le farm manuel et le combat, qui le masquaient alors que le test continuait (il ne s'affichait donc plus). Après 3 s, un envoi I / PostMessage accepté par Windows ferme le panneau et journalise « Clavier validé automatiquement » ; en cas d'échec le panneau permet de réessayer. La calibration ne masque plus le panneau ; les règles des autres barres sont inchangées.
- Overlay : Ctrl garde son rôle (quadrillage de sorts et bandeau au survol) ; seul le panneau de validation reste affiché et cliquable sans Ctrl, pour ne pas gêner le test d'inventaire.
- Validation clavier : plus de panneau ni de question — après le test I, un envoi réussi vaut validation ; le panneau ne s'ouvre plus tout seul. La fenêtre n'exige jamais Ctrl, il sert seulement à garder le bandeau affiché au survol.
- Engagement : l'armer pendant un combat est accepté (il vaut pour le prochain) au lieu d'être refusé, ce qui bloquait PRÊT et invocation pour tout le combat ; les tentatives F1 repartent à chaque phase de placement.
- Validation clavier : le panneau s'efface dès que la souris le survole, sauf la question de confirmation qui a besoin d'un clic.
- Validation clavier : le panneau de test d'inventaire revient — à la sélection d'une fenêtre et quand une analyse attend un clavier validé — et reste ouvert jusqu'à la réponse.
- Validation clavier : elle ne dépend plus du handle enfant qui a reçu le test (le jeu le recrée, la validation expirait aussitôt) ; elle suit la fenêtre cible, et chaque envoi re-vérifie le destinataire.
- Détection : le rapport hauteur/largeur des groupes et des monstres ne dépend plus de la taille de la capture ; le mélanger aux deux axes sur un client non 16:9 (1500 × 1400) rejetait toutes les composantes et les monstres disparaissaient.
- Validation du clavier : plus d'ouverture automatique (à la sélection d'une fenêtre ou au lancement d'une analyse) ; le panneau recouvrait le jeu et cassait les essais. Elle reste disponible dans Souris et entrées.
- Bouton d'action : la bande de hauteur passe à 2–9 % du client (mesure en jeu : 44 px sur 1400, soit 3,1 %) ; à 4–8 % le bouton n'était jamais reconnu sur une grande fenêtre, donc ni PRÊT ni invocation.
- Combat : bouton « FIN DE TOUR » prioritaire sur le placement et la sortie de combat. Invocation au centre d'un losange bleu confirmé par la grille et par le sol avant sélection ; aucun clic sur une case douteuse.
- Combat : le bouton d’action vert bloque tout réengagement et clic de monstre et permet les invocations même sans libellé lisible. Sans le gabarit « FIN DE TOUR », il est traité comme « PRÊT » ; l’OCR ne sert qu’au diagnostic.
- Sessions : état cohérent entre tableau de bord et overlay ; pause manuelle sans redémarrage implicite, suspension des sessions non sélectionnées et nettoyage des données de l'ancienne cible. Relâchement de Z au destinataire initial en cas d'annulation ou de fermeture.
- HUD : données typées, grille accessible sous Ctrl après calibration, confirmation de fin affichée seulement en combat et traitement des échecs de création/rendu Win32.
- Capture : vérification de la sélection du bitmap, du focus et des dimensions. Diagnostic UIA : refus d'invoquer sur une recherche tronquée.
- OCR : délais par appel et par analyse, tâches simultanées bornées, validation des régions et remontée des erreurs de lecture du résultat.
- Combat : verrou conservé quand l'engagement est désactivé ou que le résultat reste visible ; pas de nouveau clic sur placement ou HUD de tour détecté. Compte à rebours Échap calculé à partir d'une seule lecture du temps. Raccourcis de sorts indépendants de l'ordre du catalogue.
- README aligné sur les fonctionnalités présentes ; validation réelle Windows en attente.

## 0.5.3
- Routage des messages vers le HWND sous le point et diagnostic de classe.
- SendInput hors VM avec consentement et restauration conditionnelle du curseur.


## 0.5.2
- Ciblage souris par raccourci ² ou F9 après armement.
- Cercle de ciblage transparent pendant le compte à rebours.


## 0.5.1
- Compte à rebours et résultat API sur overlay.
- Diagnostic Win32 et validation des fenêtres enfants.


## 0.5.0
- Diagnostic manuel des clics par session, trois méthodes Win32.
- Délai de préparation et annulation F8 avant émission.
- Compilation non vérifiée.


## 0.4.6
- Maintien de Ctrl pour conserver le bandeau visible au survol.
- Indication clavier sous le chronometre.
- Validation Windows en attente.


## 0.4.5
- Bouton lecture/pause contextuel unique sur overlay.
- Arret complet conserve dans interface principale.
- Validation Windows en attente.


## 0.4.4
- Contour de fenetre colore selon l'etat de session, comme le logo.
- Compilation Windows non verifiee.


## 0.4.3
- Etat actif, pause ou arret et chronometre par session sur overlay.
- Boutons colores selon etat, rendu BGRA/DWM conserve.
- Compilation et rendu non verifies.


## 0.4.2
- Boutons lecture, pause et arret sur le bandeau du jeu.
- Bandeau permanent, commandes propres a la session selectionnee.
- Rendu BGRA/DWM conserve ; validation Windows en attente.


## 0.4.1
- Cartes de session avec etat lisible et indicateur vectoriel.
- Creation explicite et confirmation avant fermeture.
- Compilation non verifiee.


## 0.4.0
- Sessions multiples avec fenetres distinctes et workers independants.
- Personnage et diagnostics propres a chaque session.
- Interface contextuelle, overlay uniquement pour la session selectionnee.
- Test unitaire ajoute, compilation et tests non executes.


## 0.3.4
- Session compacte, commandes sur une ligne et infobulles.
- Correction du literal f32 dans Stroke::new.
- Compilation v0.3.3 confirmee par utilisateur ; v0.3.4 non verifiee.

## 0.3.3
- Panneau Session modernise, icones vectorielles, etat et commandes colorees.
- Overlay inchange. Compilation Windows non verifiee.

## 0.3.2
- Overlay BGRA avec UpdateLayeredWindow et DwmFlush.
- Rendu visuel confirme par utilisateur.

Correctif v0.3.4 : erreur E0502 signalee sous Windows, corrigee en detachant le libelle de la liste des fenetres. Recompilation a confirmer.

## 0.5.4
- Modes premier plan, arrière-plan strict et activation temporaire.
- Recherche des descendants HWND sans dépendre de la fenêtre au premier plan.

## 0.5.5
- Test clavier I en arrière-plan, sans modification du moteur de clic.

## 0.5.6
- Routage clavier selon les coordonnées souris et test WM_CHAR distinct.

## 0.5.7
- Arrière-plan strict et SendMessage par défaut.
- Masquage des tests clavier non fonctionnels et des modes avec activation.

## 0.5.8
- Refonte de l'interface de test souris et journal.

- Correctif 0.5.8 : type f32 explicite pour la bordure du diagnostic.

## 0.5.9
- Restauration des tests clavier et diagnostic UI Automation asynchrone.

## 0.6.0
- Catalogue éditable des raccourcis du jeu et des 24 sorts.

## 0.6.1
- Cartes adaptatives, recherche et catégories de raccourcis.

## 0.6.2
- Correction du débordement horizontal des cartes de raccourcis.

## 0.6.3
- Raccourci C par défaut pour les caractéristiques.

## 0.6.4
- Correction du routage clavier lorsque les coordonnées souris ne sont pas initialisées.

## 0.6.5
- Confirmation du test inventaire et fermeture par PostMessage sur le même destinataire.

## 0.6.6
- Affichage persistant de l'attente de confirmation clavier sur l'overlay.

## 0.6.7
- Panneau central de validation clavier avec état actif/inactif et boutons de test, confirmation et poursuite.

## 0.6.8
- Surveillance continue du focus et panneau d'attente récurrent.
- Suspension de capture et du chronomètre, reprise automatique après retour du focus.

## 0.6.9
- Modernisation des panneaux centraux, typographie Segoe UI, coins arrondis et pause compacte.

## 0.7.0
- Détection expérimentale des limites du panneau Caractéristiques et contour de diagnostic.

## 0.7.1
- Test dédié de détection du panneau, ouverture C conditionnée au focus et clavier validé.
- Filtrage des proportions du panneau.

## 0.7.2
- Remplacement du filtre de bande continue par régions connexes ; contour candidat orange renforcé.

## 0.7.3
- Capture de la zone client visible pour diagnostiquer le suivi du panneau.

## 0.7.4
- Stabilisation du contour et tentative d'exclusion des bordures de la capture écran.

## 0.7.5
- Verrouillage des dimensions du contour et rejet des candidats de taille incohérente.

## 0.7.6
- Suppression du verrouillage permanent des dimensions ; limitation progressive des agrandissements brusques.

## 0.7.7
- Notation et ajustement des candidats selon le ratio fixe du panneau, sans verrouillage en pixels.

## 0.7.8
- Accélération du test vision et de l'overlay à une période cible de 16 ms ; réduction de la latence et du seuil de déplacement.

## 0.7.9
- Amélioration du suivi spatial, raffinement local des bordures et tolérance aux pertes brèves.

## 0.7.10
- Cadence cible du suivi adaptée à la fréquence du moniteur.

## 0.7.11
- Filtre chromatique et fermeture morphologique du masque de détection.

## 0.7.12
- Détection prioritaire du bandeau indépendamment des menus adjacents.

## 0.8.0
- OCR expérimental du nom et des six caractéristiques ; affichage HUD et actualisation manuelle.

## 0.8.1
- Correction de l'import egui du module OCR.

## 0.8.2
- HUD personnage en grille avec icônes et ajustement des zones OCR.

## 0.8.3
- Bouton Actualiser intégré à la fiche HUD et remplacement des formes manuelles par des glyphes système.

## 0.8.4
- Provisionnement automatique du moteur OCR et du modèle figés ; suppression de la dépendance au PATH.

## 0.8.5
- Installation OCR via winget si nécessaire et résolution du chemin installé.

## 0.8.6
- Pictogrammes élémentaires originaux et démarrage non bloquant en cas d'échec OCR.

## 0.8.7
- Remplacement des pictogrammes Force, Agilité et Sagesse.

## 0.8.8
- Test OCR partagé et seconde lecture des chiffres isolés.

## 0.8.9
- Recalibrage proportionnel des zones numériques et normalisation des glyphes.

## 0.8.10
- Reconnaissance complémentaire des boucles des chiffres 0 et 8.

## 0.8.11
- Séparation des commandes de diagnostic visuel et de lecture OCR.

## 0.9.0
- Première analyse des groupes via Z et bouton HUD Combat auto (observation).

## 0.9.1
- Suspension et reprise du diagnostic farming selon disponibilité clavier et focus.

## 0.9.2
- Refonte du HUD personnage et farming.

## 0.9.3
- Rendu vectoriel tiny-skia du HUD et centrage des statistiques.

## 0.9.4
- Diagnostic et déclenchement partagé de Combat auto.

## 0.9.5
- Réaffichage du dialogue de validation clavier pendant une demande farming.

## 0.9.6
- Temporisation de la pression Z et diagnostic des bandeaux.

## 0.9.7
- Remplacement de Combat auto par Analyse des groupes et repères visuels.

## 0.9.8
- Maintien Z pendant la capture et masquage du HUD au survol.

## 0.9.9
- Capture plus rapide et diagnostic OCR des niveaux et XP.

## 0.10.0
- OCR numérique normalisé et diagnostic graphique des groupes.

## 0.10.1
- Découpage proportionnel des deux lignes complètes et extraction numérique après OCR.

## 0.10.2
- Test manuel des rectangles niveau et XP sans OCR.

## 0.10.3
- Détection manuelle continue et diagnostic des erreurs de capture.

## 0.10.4
- Détection et diagnostic du bandeau complet avant OCR.

## 0.10.5
- Tableau des propositions XP et de leur validation dans les diagnostics et Farming.

## 0.11.0
- Détection directe des monstres et test de clic unique.

## 0.11.1
- Compteur permanent et interrupteur d’engagement sécurisé à clic unique.

## 0.11.2
- Détection du placement et envoi unique de F1.

## 0.11.3
- Maintien du switch ON après engagement et pendant le placement.

## 0.11.4
- Déplacement de la validation clavier avant engagement et suppression du dialogue pendant le combat.

## 0.11.5
- Fermeture du résultat par Échap et reprise conditionnelle du farming.

## 0.11.6
- Détection multi-échelle du résultat et diagnostic du verrou.

## 0.11.7
- HUD farming compact et récupération manuelle du verrou de combat.

## 0.11.8
- Rétablissement de la recherche indépendante du détecteur de victoire et diagnostics d’attente.

## 0.11.9
- Journal persistant des actions et états du farming.

## 0.11.10
- Protection contre les faux positifs de victoire et Échap prématuré.

## 0.11.11
- Suspension pendant chargement et stabilisation de la carte avant reprise.

## 0.11.12
- Déverrouillage alternatif après transition noire et retour des monstres.

## 0.11.13
- Temporisation de cinq secondes après fermeture demandée du résultat.

## 0.12.0
- Configuration des invocations sur le HUD du jeu.
- Aucun lancement automatique à ce stade.

## 0.12.1
- Remplace les huit boutons génériques par les 24 sorts et leurs raccourcis réels.

## 0.12.2
- Grille compacte de 24 icônes et calibration manuelle F9.

## 0.12.3
- Masquage au survol sauf Ctrl.
- Calibration par Ctrl + clic et journalisation.

## 0.12.4
- Correction du décalage des données des sorts.
- Quadrillage de vérification sur la barre originale.

## Invocation automatique expérimentale (main, après 0.12.4)
- Sélection par le raccourci de l'emplacement coché, attente 800 ms, comparaison des pixels bleus avant/après, clic candidat, attente 1500 ms. Calibration utilisée pour les miniatures et le quadrillage.
- Détection du tour visuelle uniquement ; OCR du tour, confirmation de réussite, double calibration et passage automatique non implémentés.
- Compilation et validation Windows non effectuées. Utilisation expérimentale uniquement.


## Correctif engagement et combat
Réinitialisation à l'armement, priorité au HUD de tour, récupération d'un combat déjà commencé, délai de confirmation de 12 secondes avec désarmement si échec, calibration combat indépendante du verrou d'engagement. Compilation et validation Windows non effectuées.
