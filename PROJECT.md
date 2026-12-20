# OsaFarm — contexte de projet ChatGPT

Depot public : https://github.com/swordcraftfr-maker/osafarm
Cible : Windows 10/11, Rust 2021, eframe/egui 0.29, windows-sys 0.59.
Objectif : prototype externe de reconnaissance visuelle et aide au choix des combats sur serveur autorisant l'automatisation, classe Osamodas.

## Version 0.13.4 — exécutable graphique Windows

- Sous-système Windows en Release. Build.cmd compile sans lancement et vérifie la signature PE, la machine x64 et le sous-système graphique avant copie à la racine.
- `src/paths.rs` détermine le dossier des profils, du journal et du runtime OCR à partir de l’exécutable. Les lancements Cargo habituels conservent les données à la racine du dépôt. Tesseract reste externe.
- 115 tests réussis sous Linux et cargo check Release pour Windows x64 GNU réussi. Clippy signale des avertissements et le formatage global reste non conforme. Le script et le lancement graphique restent à valider sous Windows.

## Version 0.13.3 — invocation en bord de mur

- Dans `src/combat_vision/tint.rs`, conserver la sélection normale en présence de voisins entiers. En secours, comparer la couverture de couleur à l’intérieur et à l’extérieur des losanges voisins prédits. Deux axes distincts sont nécessaires. La case visée conserve les contrôles de forme, de remplissage et de contours. Le filtre Terrain et les règles de placement restent inchangés.
- Rejeu local du recadrage 1039 × 398 fourni. La 0.13.2 écartait le losange complet faute de voisin entier. Avant sélection reconstitué en remplaçant le bleu de la zone par un sol olive. Un clic simulé au point local (329, 189) sur le recadrage et après insertion sans étirement à 1280 × 720, 2048 × 1017 et 2560 × 1441. La grille restée visible déclenche bien le désarmement. La réception du clic et l’apparition de la créature restent à vérifier dans le jeu.
- 113 tests Linux réussis et vérification croisée Windows x64 GNU réussie. Clippy signale des avertissements. Le module de teinte passe rustfmt, le dépôt complet reste non conforme.

## Version 0.13.2 — priorité au bouton PRÊT

- Détection du libellé court centré sur le bouton vert par géométrie des pixels clairs. Le modèle long FIN DE TOUR reste distinct. Un rectangle vert vide ne déclenche plus de clic. Un bouton grisé maintient le combat sans action.
- Le centre et les dimensions de capture doivent rester stables sur deux lectures. Le clic est prioritaire dès le premier essai. Après observation de PRÊT, aucune bascule vers F1 si la grille persiste. Un premier tour confirmé clôt le placement.
- Rejeu local du recadrage 314 × 234 fourni, inséré sans étirement à trois tailles de client (1280 × 720, 2048 × 1017, 2560 × 1441). Zone verte de 176 × 44 et centre local (132, 140). Sur trois images consécutives par scénario, un clic simulé et aucune touche. Validation Windows en jeu encore nécessaire.
- 108 tests réussis sous Linux. Vérification croisée Windows x64 GNU réussie. Clippy signale des avertissements et le formatage global reste non conforme.

## Version 0.13.1 — détection et engagement des groupes

- `src/farming/silhouettes.rs` compare le contraste sur seize rayons à huit tailles. La détection exige une silhouette voisine de taille comparable et un alignement compatible avec la grille. Les doublons sont éliminés avant de compléter la liste avec le filtre historique.
- Sur la capture utilisateur de 2048 × 1017, la 0.13.0 retenait une seule silhouette en bas à droite. La nouvelle version en retient 14 sur les 16 visibles, réparties dans les trois groupes. Deux relectures de la même image produisent un seul clic simulé en (1744, 780). Sur les copies de largeur 1280, 1600 et 2560, respectivement 15, 14 et 13 candidats, avec la même première cible. Les captures restent privées.
- L’engagement et son test manuel suivent le mode de clic sélectionné. Le mode physique contrôle le premier plan et l’état de la souris. Une nouvelle tentative privilégie un autre groupe après quatre secondes. Les contrôles Win32 réels restent à valider en jeu.
- 106 tests réussis sous Linux en parallèle et en série. Vérification croisée Windows x64 GNU réussie. Clippy signale des avertissements. Le nouveau module passe rustfmt, le dépôt complet reste non conforme.

## Version 0.13.0 — suivi des invocations et fin de combat

- Navigation réduite à cinq pages. Les outils de personnage et de groupes sont conservés dans Vision & OCR.
- `src/session/plan.rs` gère les objectifs, l’état manuel et estimé, ainsi que les profils JSON locaux validés avant application. Le masque des objectifs atteints est distinct de celui des tentatives du tour. Ne pas déduire une présence certaine de la disparition de la grille.
- `src/session/result.rs` localise une croix dans un bandeau de résultat et suit les occurrences horodatées du chat. Les lectures Tesseract passent par le pool borné. Aucun lancement de lecture du chat pendant un ciblage en attente. Un clic de fermeture utilise la méthode de combat choisie.
- Vérification locale sur les recadrages fournis avec Tesseract Linux. Deux occurrences à 00:50 et croix vers (549, 69) sur le recadrage 708 × 322. Résultats retrouvés après insertion sur fond uni à 1280 × 720 et 2560 × 1441. Les captures privées restent hors du dépôt.
- 100 tests Linux réussis en parallèle puis en série. Vérification croisée Windows x64 GNU réussie. Clippy signale des avertissements. Les essais en jeu restent nécessaires pour vérifier le traitement du clic, les thèmes du chat et les variations d’échelle. Le formatage global historique reste à reprendre.

## Version 0.12.8 — teinte des cases

- Le mode Couleur seule utilise la teinte HSV dans le secteur bleu. Il retire le bleu préexistant avant de construire les composantes connexes. Il exclut les pixels trop proches du gris et contrôle les contours forts au cœur de la case avant sélection. Aucun vote sur la palette du terrain. Le filtre de la 0.12.7 reste sélectionnable.
- Le diagnostic permet de prélever la couleur sur une image figée puis de régler la tolérance. Même réglage pour l’aperçu, le ciblage et la vérification différée. Aucun changement de la méthode d’entrée Windows.
- Sur les recadrages fournis, 11 candidats par image seule. Les 12 scénarios précédents rejoués avec références reconstituées produisent un clic simulé dans chacun des huit cas positifs et zéro dans les quatre cas déjà bleus ou inchangés. Le jeu Windows et la variante défaillante exacte restent à vérifier.
- 90 tests sous Linux et vérification croisée Windows x64 GNU réussis. Clippy signale des avertissements et le formatage global reste non conforme.

## Version 0.12.7 — variantes de terrain

- Le premier passage reste prioritaire. La détection d’un ancien aperçu sombre au cœur est renforcée. En cas d’échec, la seconde analyse valide deux axes modifiés et une couleur finale cohérente. Un dégradé de déplacement hors palette doit être retrouvé au centre et sur les deux témoins. La comparaison de la grille après clic tient compte des cases de luminosité différente.
- Rejeu local des deux recadrages fournis avec référence avant sélection reconstituée. Les centres de ciblage initiaux restent (348, 214) sur le recadrage clair de 669 × 429 et (217, 233) sur le recadrage olive de 511 × 404. Coordonnées locales uniquement. Les images du joueur ne sont pas publiées.
- Simulation de deux observations successives par scénario avec un sort en attente. Sur chaque recadrage, un seul ordre de clic pour l’image initiale, l’assombrissement, la désaturation et le dégradé de déplacement. Aucun pour les références déjà bleues ou identiques. Ces variantes sont synthétiques. Le jeu Windows et la réception du clic ne sont pas validés par ce test.
- 84 tests sous Linux. Vérification croisée Windows GNU x64, Clippy avec avertissements et écarts de formatage global.

## Version 0.12.6 — surcouche et clics

- Bandeau de 312 × 56 pixels avec commandes complémentaires sous Ctrl. La calibration garde son indication. Le cache de rendu suit aussi la transition en combat.
- Choix par fenêtre entre PostMessage et SendInput pour les clics de combat. Aucune bascule implicite. Vérifications de la fenêtre active, du destinataire, des dimensions client, des coordonnées et de la position réelle avant envoi physique. Le curseur reste sur la cible. L’engagement hors combat utilise toujours PostMessage.
- Contrôle différé de la case ciblée avec une tolérance de quatre pixels par axe. Le maintien de la case ou un changement de dimensions désarme. Le changement de la grille ne prouve ni la consommation de PA ni l’apparition d’une invocation.
- Sous Linux, 79 tests réussis et vérification croisée Windows x64 GNU. Clippy signale des avertissements et le formatage global reste à reprendre. À vérifier en VM Windows avec le jeu au premier plan, notamment la lisibilité à différents DPI et la réaction aux événements de souris.

## Version 0.12.5 — ciblage et diagnostic

- La page Combat affiche la phase, l’engagement et le nombre de sorts cochés. Le diagnostic avant/après consomme sa référence après comparaison. Une image seule ne permet pas de confirmer une cible.
- La largeur maximale des losanges d’invocation passe à 25 % de la zone capturée. La détection du placement garde ses propres bornes. Le filtre supplémentaire compare les écarts entre canaux sur deux axes avant et après le sort, pour des cases de luminosité différente.
- Une animation sans bouton ni grille peut conserver la référence pendant moins de 900 ms. Un bouton inactif annule la sélection. Une référence de plus de 1,5 s ou des dimensions différentes interdisent le clic.
- Rejeu local du recadrage 511 × 404 après sélection : 11 centres détectés contre zéro initialement, aucun au centre du personnage. Le recadrage ne représente pas nécessairement la taille de la fenêtre complète. Aucune image réelle avant sélection pour cette scène.
- Vérification sous Linux : 73 tests, contrôle croisé Windows GNU x64 et Clippy (avertissements). Formatage global non conforme à rustfmt. Aucun lancement du client Windows. À contrôler en VM : deux zones, plusieurs zooms, masquage du bouton et réception du clic.

## Historique v0.3.4
Capture GDI en arriere-plan, diagnostic FPS et latence, overlay BGRA/DWM valide visuellement en v0.3.2 selon utilisateur. Panneau Session avec icones vectorielles, commandes colorees et etat de session. Compilation v0.3.3 confirmee par utilisateur avec avertissement f32. v0.3.4 compacte le panneau et corrige cet avertissement, compilation non verifiee. OCR non implemente.

## Priorites
1. Verifier compilation et tests Windows.
2. Fiabiliser capture et diagnostic de fenetre.
3. Ameliorer interface et ajouter calibration visuelle.
4. OCR des PV, PA, PM, XP, niveaux et groupes ; afficher confiance et donnees inconnues.
5. Bestiaire local versionne, verifier les differences du serveur.
6. Historique de progression, estimation XP/minute et risque incluant renforts.
7. Navigation et combat seulement apres validation des observations et autorisation du serveur.

## Fiabilité des sessions (après 0.12.4)
- Diagnostic sans clic : capture client figée, masque de losange intérieur, présence de voisins et marqueurs rapportés à la taille de l’aperçu. Journal `INVOCATION PREVIEW` : dimensions, nombre et centres. Ne change pas le filtre automatique avant/après ni l’envoi des actions.
- Motif sur deux axes : pour un sol de teinte non répertoriée, les voisins diagonaux doivent être sur deux axes et proches en teinte initiale. Le changement bleu doit être cohérent avec celui du centre sur tout le cœur et au moins 94 % de l’intérieur. Rejeu local sur capture réelle après sélection et image avant reconstituée ; essai du jeu encore nécessaire.
- Deuxième journal : le premier aperçu reconnaît les losanges, mais la palette avant capture ne couvre qu’environ 4 % des pixels intérieurs. Comparaison locale vert → bleu fondée sur les écarts observés au centre, avec forme, deux voisins, couverture minimale et aucun défaut au cœur. Les aperçus déjà bleus restent refusés ; test synthétique, pas de validation en jeu.
- Journal en jeu : sur les 24 dernières sélections, 23 sans cible, une cible envoyée. Parmi les rejets visibles, le vert à `(89,173,33)` et `(94,178,38)` ne passait pas le filtre avant le sort ; ses écarts de canaux sont reconnus dans le dégradé. Les images déjà bleues avant sélection restent exclues ; ce correctif ne confirme pas la réception du clic.
- Ressemblance des cases : ratios isométriques inchangés, dominance bleue et changement local avant/après. Cœur strict, jusqu’à 4 % de défauts de l’aperçu hors du cœur ; palette du sol connue ou cœur homogène et deux voisins concordants pour une teinte inconnue. Les aperçus préexistants restent exclus. Le journal détaille homogénéité, voisins et défauts de l’aperçu.
- Palette d’une autre zone : le ciblage reconnait le bleu moins saturé au cœur des losanges et les deux teintes olive du sol. La palette de placement n’est pas élargie. Le rejeu de l’image fournie (référence de sol reconstituée) retient neuf cases ; ni l’image avant réelle ni la réception du clic ne sont vérifiées par ce rejeu.
- Calibration sur capture : la fenêtre sélectionnée est capturée sans activation. Le rectangle tracé dans l’aperçu est rapporté aux dimensions de la capture ; validation explicite et même échantillonnage des 24 emplacements que la méthode de la surcouche. Changer de session ou de fenêtre annule la capture en cours.
- Calibration guidée : le bouton de Raccourcis et celui de la surcouche partagent la même transition, avec arrêt de l’engagement ; le premier coin est matérialisé par un repère transparent. Le rectangle confirmé sert à l’aperçu et à la référence des sorts.
- Priorité des invocations : permutation des 24 emplacements par session, remise à l’ordre numérique au changement de fenêtre. Un sort exclu, grisé ou déjà tenté n’est pas choisi, quel que soit son rang.
- PRÊT : sur placement stable, un clic sur le bouton détecté peut remplacer le deuxième F1, ou servir lorsque le clavier n’est pas validé. La cadence de 750 ms et le plafond global de trois envois sont conservés. La grille seule conserve le chemin clavier.
- Disponibilité des sorts : comparaison de l’intérieur des icônes calibrées à dimensions identiques ; une baisse concordante de saturation et de luminosité sur la majorité des pixels colorés est requise, sans assimiler un écran noir à du gris. Les sorts déjà essayés sont séparés des sorts grisés. Le passage anticipé nécessite deux observations ; sans référence, aucun sort n’est réputé grisé.
- Fin de tour : le masque des sorts essayés est réinitialisé après deux images consécutives du bouton inactif, pas sur une image ambiguë. La fin de tour utilise le raccourci validé ou le centre du bouton actif détecté. Une seule relance après 1,2 s, si le bouton est resté actif ; une image ambiguë annule la relance. Pas de fin automatique sans sort configuré.
- Détection hors combat : la capture 2559 × 1439 d’Incarnam (Lac) rejoue zéro candidat à 24/1280 et 15 silhouettes visibles à 18/1280. Le correctif reste relatif à la largeur ; tests à trois tailles avec un petit monstre, une tache trop étroite et un décor plat. L’engagement en jeu n’est pas validé par ce rejeu.
- Palette d’invocation : le journal du 19 décembre a montré zéro pixel de sol reconnu, avec des centres `(97,189,80)` et `(101,193,84)` avant le premier sort. Ces mêmes teintes apparaissent dans le dégradé de la zone de déplacement sur une capture réelle, jusque vers `(55,172,28)` en périphérie. La palette reconnaît ce dégradé avec des écarts entre canaux contrôlés, sans modifier la géométrie ni le refus des aperçus bleus préexistants.
- Validation du sol d’invocation : le rayon relatif 0,78 reste strict au cœur ; jusqu’au rayon 0,98, au moins 94 % des pixels doivent correspondre au sol, sans bleu préalable. Le bleu intérieur après sélection et le voisinage isométrique restent exigés. En cas de rejet, le diagnostic sépare cœur, bord et aperçu préexistant.
- Invocation : le différentiel avant/après valide l’aperçu et la case avant le clic (dès 80 ms, décision finale au premier échantillon à partir de 900 ms). Le tour actif autorise une cadence minimale de 125 ms sans accélérer le placement ni la carte ; pas de répétition aveugle si le raccourci ne produit pas de zone. La consommation de PA et l’apparition de l’invocation restent à confirmer sur des captures réelles.
- Placement : F1 reste borné à trois tentatives. Le suivi d'envoi ne se termine que sur un tour actif stable ou à la réinitialisation du combat ; un placement toujours visible après le plafond est signalé séparément et une seule fois.
- Analyse des groupes : la décision d'envoyer Z repose sur la dernière observation explicite d'une carte hors combat ; une capture réussie n'est pas à elle seule une preuve. Sur une perte de cette preuve pendant le maintien, la demande est annulée sans relance.
- Engagement : suivi du candidat selon une distance maximale de 2 % par axe entre observations de même taille. Capture indisponible ou phase ambiguë : la continuité du candidat est perdue. Deux envois maximum par cycle, dont un seul sur un autre groupe après 4 s sans confirmation ; la transition de combat remet le cycle à zéro. Aucun accès réseau ou mémoire du client.

## Regles
Ne pas modifier le client, injecter de DLL, lire sa memoire ni intercepter le reseau. Ne pas promettre de clic arriere-plan universel. Ne jamais inventer un test reussi. Conserver Lancer.cmd, documenter les changements, ignorer donnees locales et secrets. Travailler uniquement sur swordcraftfr-maker/osafarm.

Correctif v0.3.4 : erreur E0502 signalee sous Windows, corrigee en detachant le libelle de la liste des fenetres. Recompilation a confirmer.

## Etat v0.4.0
Gestion multi-session dans src/session.rs, captures independantes, personnage isole, interface de selection et tableau de bord contextuel. Pas de persistance ni OCR. Test unitaire d'isolation ajoute mais non execute. Compilation Windows a confirmer.

## Etat v0.4.1
Ergonomie des sessions : cartes cliquables, indicateurs dessines, creation explicite, confirmation de fermeture. Isolation inchangee. Compilation a confirmer.

## Etat v0.4.2
Commandes natives de capture sur overlay BGRA/DWM, sans activation de la fenetre de commande. Routage vers la session proprietaire. Compilation et comportement des clics a verifier.

## Etat v0.4.3
Chronometre monotone par session, pause et reprise, remise a zero a l'arret. Bandeau actualise a la seconde et lors des changements d'etat. Compilation non verifiee.

## Etat v0.4.4
Contour turquoise en observation, ambre en pause, gris a l'arret. Redessin sur changement d'etat ou geometrie, rendu BGRA/DWM conserve.

## Etat v0.4.5
Bouton contextuel unique sur overlay, arret complet dans interface principale. Compilation non verifiee.

## Etat v0.4.6
Masquage du bandeau au survol, neutralise par maintien de Ctrl. Indication sous le chronometre. Compilation non verifiee.

## Etat v0.5.0
Diagnostic manuel par session dans src/input/mod.rs. Pas de souris indépendante native, pas de répétition automatique. Compilation et tests Windows à confirmer.

## Etat v0.5.1
Notification de test sur overlay, diagnostic Win32 amélioré. Compilation Windows non vérifiée.

## Etat v0.5.2
Ciblage au curseur, raccourci armé à usage unique et cercle transparent pendant le délai. Validation Windows en attente.

## Etat v0.5.3
Routage vers HWND sous le point à l'émission, vérification du focus, SendInput autorisé hors VM avec consentement et restauration conditionnelle. Validation Windows en attente.

## Etat v0.5.4
Trois modes de diagnostic des entrées. Activation via SetForegroundWindow sans contournement des restrictions Windows. Validation Windows en attente.

## Etat v0.5.5
v0.5.4 fonctionnelle selon utilisateur, mode exact non précisé. Diagnostic clavier I sans activation, destinataire focus du thread si descendant valide, sinon HWND principal. Validation Windows en attente.

## Etat v0.5.6
Diagnostic clavier sur descendant sous les coordonnées souris, WM_CHAR séparé, journal de classe et focus. Clavier arrière-plan non validé.

## Etat v0.5.7
Arrière-plan strict uniquement, SendMessage par défaut. Clavier non fonctionnel selon utilisateur ; privilégier les commandes graphiques. Compilation à vérifier.

## Etat v0.5.8
Refonte ergonomique du diagnostic souris, arrière-plan strict conservé. Validation Windows en attente.

Compilation Windows v0.5.8 confirmée par utilisateur avec avertissement float_literal_f32_fallback ; correctif explicite f32 publié, recompilation à confirmer.

## Etat v0.5.9
Tests clavier historiques restaurés, exploration UIA limitée à 200 éléments et invocation par nom unique. Worker PowerShell sans dépendance Cargo supplémentaire. Validation Windows en attente.

## Etat v0.6.0
Catalogue de raccourcis AZERTY dans Paramètres. Maintien Y obligatoire, Ctrl pour seconde barre. Valeurs inconnues non inventées. Persistance et moteur de maintien à développer. Compilation à confirmer.

## Etat v0.6.1
Refonte ergonomique des raccourcis, 51 commandes conservées. Persistance et émission inchangées.

## Etat v0.6.2
Correction du layout hérité horizontal des cartes de raccourcis. Validation Windows et redimensionnement à confirmer.

## Etat v0.6.3
C ouvre les caractéristiques selon utilisateur. Prévoir ouverture par PostMessage, confirmation visuelle du panneau, lecture OCR calibrée et fermeture contrôlée. Non implémenté à ce stade.

## Etat v0.6.4
Régression clavier signalée. Recherche du HWND Chromium, coordonnées centrales si non initialisées, refus si ambigu. Hypothèse à vérifier sur Windows.

## Etat v0.6.5
Validation clavier manuelle via inventaire, fermeture demandée sur confirmation et HWND mémorisé par diagnostic. Pas de vérification OCR ni pause automatique du farming implémentée.

## Etat v0.6.6
Message overlay persistant pendant la confirmation inventaire ; pas de changement de focus ni pause du moteur.

## Etat v0.6.7
Panneau central indépendant du survol, boutons natifs sans activation. Affiché à la sélection de cible ou test PostMessage. Pas de pause du moteur ni validation OCR.

## Etat v0.6.8
Surveillance du focus à chaque tick de session sélectionnée. Pause automatique distincte de la pause manuelle ; reprise de capture au retour du focus. Validation clavier conservée. Pas de moteur farming opérationnel.

## Etat v0.6.9
Refonte visuelle des panneaux natifs sans changement de la logique de focus. Rendu BGRA conservé.

## Etat v0.7.0
Détecteur visuel expérimental sans OCR, rectangle suivi par overlay transparent. Ouverture manuelle C ; ouverture automatique et reconnaissance du titre à venir. Faux positifs possibles.

## Etat v0.7.1
Détection activée uniquement par test dédié ; C envoyé une fois au HWND clavier validé. Heuristique de proportions, pas encore de template matching ni OCR.

## Etat v0.7.2
Détection par composantes connexes sous-échantillonnées, filtrage souple des proportions et densité. Pas de reconnaissance sémantique du titre.

## Etat v0.7.3
Capture GDI écran limitée à la zone client active, plutôt que DC de fenêtre potentiellement obsolète. Pas de capture arrière-plan dans ce mode.

## Etat v0.7.4
Stabilisation temporelle du candidat et SetWindowDisplayAffinity sur les quatre bordures. Exclusion non garantie selon le mode de capture. Limites extérieures encore à affiner.

## Etat v0.7.5
Dimensions du candidat verrouillées après cinq observations proches ; tolérance de taille 8,3 %, position libre. Un changement d'échelle interne sans changement de résolution nécessite de relancer le test.

## Etat v0.7.6
Régression signalée en v0.7.5 ; suppression du rejet par taille verrouillée. Croissance brusque limitée à 8 px par observation, aucun rejet par taille dans le suivi.

## Etat v0.7.7
Ratio de référence 0,584 ; pénalité progressive autour de 5 %, sans nouveau rejet strict. Rectangle inscrit dans la composante détectée, croissance proportionnelle. Les bordures réelles ne sont pas encore reconnues indépendamment.

## Etat v0.7.8
Capture et UI visent environ 60 Hz en test actif ; 30 Hz capture et 10 Hz UI hors test. DwmFlush et temps de calcul peuvent limiter la fréquence réelle.

## Etat v0.7.9
Suivi avec préférence de continuité, ajustement de position par contraste local ±12 px et confirmation des sauts. Le ratio reste fixe ; la taille réelle peut encore être mal estimée. Fréquence cible inchangée.

## Etat v0.7.10
MonitorFromWindow et EnumDisplaySettingsW déterminent la fréquence nominale. Capture en test actualisée chaque seconde ; UI adaptée au moniteur. Pas de garantie de cadence réelle ni de synchronisation VBlank stricte.

## Etat v0.7.11
Filtre chromatique privilégiant des canaux rouge et vert proches, pour distinguer le panneau du décor cyan ; fermeture locale des interruptions du masque. Reconnaissance par motif toujours à développer.

## Etat v0.7.12
Ancrage heuristique du bandeau par couleur, transition supérieure, texte clair et occupation interne ; dimensions déduites du ratio. Pas de reconnaissance textuelle ni de template matching à ce stade.

## Etat v0.8.0
OCR externe Tesseract, régions proportionnelles et validation chromatique des icônes. Lecture asynchrone, inconnues conservées comme Option. HUD latéral. Pas de validation OCR réelle, ni de délai maximum du processus externe.

## Etat v0.8.1
Correction E0433 signalée sous Windows : import eframe::egui dans character_ocr.rs. Compilation à confirmer.

## Etat v0.8.2
HUD natif GDI en grille, pictogrammes dessinés sans dépendance ; zones OCR élargies, calibration à confirmer.

## Etat v0.8.3
Commande HUD sans activation, actualisation uniquement jeu actif et sans OCR en cours. Pictogrammes via polices système ; rendu et correspondance des glyphes à vérifier.

## Etat v0.8.4
Runtime OCR local versionné, provisionnement automatique par PowerShell, modèle figé, chemin absolu au dépôt de compilation. Pas de binaire distribué dans Git ; installation NSIS et compilation non validées. Les DLL locales ne sont pas individuellement contrôlées.

## Etat v0.8.5
Provisionnement via winget, recherche des emplacements usuels et validation version/langue. Le modèle est celui du paquet, non vérifié par empreinte individuelle. Validation Windows requise.

## Etat v0.8.6
Icônes vectorielles originales rasterisées en mémoire, sans police ni ressource officielle. Échec de préparation OCR non bloquant ; version moteur toujours figée. Cause exacte de l'échec utilisateur non connue.

## Etat v0.8.7
Symboles élémentaires corrigés selon choix utilisateur ; OCR inchangé.

## Etat v0.8.8
Actualisation partagée entre les deux pages. OCR numérique : PSM 7 puis PSM 10 pour valeur isolée ou non reconnue ; désaccord non arbitré. Validation Windows requise.

## Etat v0.8.9
Lecture proportionnelle des six valeurs, sans veto chromatique des icônes ; recadrage des pixels clairs et normalisation de taille. Dépend toujours de la précision du rectangle détecté.

## Etat v0.8.10
Analyse des trous fermés et proportions du glyphe PGM pour 0/8, uniquement en lecture isolée ou illisible. Désaccord sans corroboration reste inconnu. Validation réelle requise.

## Etat v0.8.11
Diagnostic visuel indépendant de l'envoi C ; test complet via actualisation partagée, boutons désactivés pendant lecture. Compilation Windows à confirmer.

## Etat v0.9.0
Détecteur expérimental de bandeaux, classement XP brute puis niveau. Pas de clic ni validation de combat ; calibration Windows requise.

## Etat v0.9.1
Garde clavier/focus/session/OCR avant analyse farming, résultats en cours abandonnés lors d'une suspension. Reprise de la demande par nouvel envoi Z. Pas de clic automatique. Validation Windows requise.

## Etat v0.9.2
HUD natif réorganisé ; état farming intégré au panneau et bouton contextuel. Moteur inchangé, observation uniquement.

## Etat v0.9.3
Migration graphique progressive : tiny-skia pour les cartes et boutons du HUD, GDI pour le texte et UpdateLayeredWindow pour la composition. Pas de migration GPU à ce stade.

## Etat v0.9.4
Commande farming commune HUD et diagnostic ; démarrage explicite de la session sur demande. Cause exacte du défaut HUD non confirmée.

## Etat v0.9.5
Suppression du verrou de présentation unique du dialogue clavier pendant le farming. Validation I toujours requise.

## Etat v0.9.6
Test de pression Z temporisée via PostMessage. Réaction effective du jeu non confirmée.

## Etat v0.9.7
Analyse visuelle uniquement ; résultats temporaires huit secondes, effacés à la perte de focus. Validation Windows requise.

## Etat v0.9.8
Pression Z maintenue pendant la capture, relâchement sur annulation et perte de focus ; HUD masqué au survol. Validation Windows requise.

## Etat v0.9.9
Temporisation 350 ms ; diagnostic OCR brut des candidats. Seuil XP expérimental 105.

## Etat v0.10.0
Diagnostic conservé après expiration des rectangles. Découpes proportionnelles expérimentales et accord de deux lectures numériques requis. Validation Windows requise.

## Etat v0.10.1
OCR des deux lignes complètes, extraction par libellés et accord de deux lectures. Ratios estimés sur capture utilisateur, non validés en exécution.

## Etat v0.10.2
Diagnostic géométrique manuel, capture toutes les 200 ms pendant Z actif. Validation Windows requise.

## Etat v0.10.3
Diagnostic manuel continu au premier plan, dialogue clavier masqué pendant le test. Filtre chromatique expérimental.

## Etat v0.10.4
Détection de rectangles complets, rapport hauteur/largeur 0,55 à 4, remplissage minimal 55 %. Validation Windows requise.

## Etat v0.10.5
Conservation des candidats géométriques et affichage des propositions XP individuelles. Classement indicatif, aucune action automatique.

## Etat v0.11.0
Détection chromatique et géométrique sans OpenCV. Cible proche du centre écran, pas de localisation personnage. Clic unique explicite, entrée en combat non vérifiée.

## Etat v0.11.1
Compteur de candidats visuels, dernière valeur conservée hors focus. Engagement à clic unique uniquement, session active requise. Pas de reconnaissance de fin de combat.

## Etat v0.11.2
F1 sur placement détecté après clic d’engagement, clavier validé requis. Verrou de combat jusqu’à arrêt manuel ; fin de combat non détectée. Seuils expérimentaux.

## Etat v0.11.3
Switch indépendant du verrou de combat. Pas de réengagement tant que la fin du combat n’est pas reconnue ; cette reconnaissance reste à implémenter.

## Etat v0.11.4
Engagement conditionné au clavier validé. Dialogue masqué pendant placement et combat verrouillé. Fin de combat toujours non reconnue.

## Etat v0.11.5
Détection chromatique du résultat, deux observations avant Échap, trois observations sans résultat avant réengagement. Pas de reconnaissance textuelle VICTOIRE ; faux positifs possibles. Validation Windows requise.

## Etat v0.11.6
Détection chromatique multi-échelle expérimentale, sans OCR. Le verrou reste actif si aucun résultat n’a été observé. Validation Windows requise.

## Etat v0.11.7
HUD recentré sur farming. Confirmation manuelle de fin disponible si le résultat est manqué ; réactivation explicite nécessaire. OCR personnage conservé dans les diagnostics. Reprise automatique non validée.

## Etat v0.11.8
Correction de la régression du détecteur de victoire hors combat. Diagnostics des gardes d’engagement. Validation Windows requise.

## Etat v0.11.9
Journal persistant par session et processus. Écriture synchrone à chaque changement et toutes les 10 secondes ; erreurs sur stderr. Pas de rotation. Aucun changement de stratégie de combat. Validation Windows requise.

## Etat v0.11.10
Confirmation textuelle obligatoire avant fermeture automatique. OCR asynchrone, délai minimal cinq secondes après F1. Si F1 manuel ou OCR échoue, récupération manuelle nécessaire. Validation Windows requise.

## Etat v0.11.11
Chargement détecté par noir central ou erreur de capture. Quatre observations non noires avant actions. Le verrou exige toujours un résultat confirmé ; un écran noir seul ne prouve pas la fin du combat. Validation Windows requise.

## Etat v0.11.12
Retour de carte alternatif sans OCR de victoire. Écran noir réel après F1 + délai de cinq secondes, quatre captures non noires puis trois observations avec candidats sans placement ni résultat visuel. Heuristique : ne prouve pas formellement le retour hors combat. Validation Windows requise.

## Etat v0.11.13
Temporisation après Échap réussi au niveau API ; résultat encore détecté maintient le verrou. Aucun renvoi automatique. Validation Windows requise.

## Etat v0.12.0
Sélection des huit premiers emplacements d’invocation sur overlay. Masque en mémoire par session, désactivé par défaut. Calibration, reconnaissance du tour et exécution à développer. Compilation Windows non vérifiée.

## Etat v0.12.1
Overlay relié au profil de raccourcis existant, ordre numérique des 24 sorts. Configuration en mémoire, exécution non implémentée. Validation Windows requise.

## Etat v0.12.2
Calibration manuelle et miniatures statiques par session. Pas de persistance ni exécution des sorts. Validation Windows requise.

## Etat v0.12.3
Masquage au survol des panneaux principaux et contrôles, calibration Ctrl + clic. Clic physique transmis au jeu ; validation Windows requise.

## Etat v0.12.4
Indices masque, calibration et icônes corrigés. Quadrillage transparent 24 cases après calibration, visible sous Ctrl. Validation Windows requise.

## Invocation automatique expérimentale (main, après 0.12.4)
- Sélection par le raccourci de l'emplacement coché, attente 800 ms, comparaison des pixels bleus avant/après, clic candidat, attente 1500 ms. La calibration sert aux miniatures et au quadrillage de repérage.
- Détection du tour visuelle uniquement ; OCR du tour, confirmation de réussite, double calibration et passage automatique non implémentés.
- Compilation et validation Windows non effectuées. Utilisation expérimentale uniquement.


## Correctif engagement et combat
Réinitialisation à l'armement, priorité au HUD de tour, récupération d'un combat déjà commencé, délai de confirmation de 12 secondes avec désarmement si échec, calibration combat indépendante du verrou d'engagement. Compilation et validation Windows non effectuées.


## Politique de développement et de validation

- Identifier une référence stable avant toute évolution fonctionnelle.
- Développer directement sur main à la demande du propriétaire ; conserver des commits isolés et réversibles, et vérifier les changements avant publication.
- Isoler les changements clavier, engagement, combat et overlay.
- Remplacer progressivement les protocoles textuels positionnels par des structures typées.
- Ajouter des tests de non-régression pour chaque défaut corrigé.
- Exiger cargo fmt --check, cargo check, cargo clippy et cargo test dans une CI Windows pour chaque évolution.
- Distinguer compilation, tests automatisés et validation réelle dans le jeu. Ne jamais annoncer une validation non effectuée.
- En cas de régression, privilégier le diagnostic reproductible ou le retour au dernier état validé plutôt que l'accumulation de correctifs.

## Revue de fiabilité (non publié ; base 12cec0e)

- L'état affiché ne dépend plus du texte de diagnostic GDI. La pause manuelle annule les demandes en cours ; les captures des sessions non sélectionnées sont suspendues. Un changement de fenêtre invalide coordonnées, clavier, calibration et résultats liés à l'ancienne cible. Le relâchement de Z utilise le destinataire initial, y compris à la fermeture.
- Le HUD reçoit des champs typés. La grille calibrée apparaît avec Ctrl hors mode calibration ; la confirmation de fin n'est proposée qu'en combat. Les fenêtres d'overlay invisibles ne sont plus créées d'avance, et les échecs de rendu/positionnement sont traités sans conserver de contrôle actif périmé.
- Les échecs GDI sont vérifiés avant la lecture du bitmap ; la capture n'est acceptée que si le focus de la cible est toujours valide. L'invocation UIA refuse une recherche tronquée, qui ne démontre pas l'unicité.
- Tesseract est limité à cinq secondes par appel, avec un budget par analyse et au plus trois tâches OCR simultanées. Une annulation ignore le résultat sans interrompre immédiatement le processus ; un échec OCR de victoire n'est plus assimilé à une réponse négative. Les dimensions d'image et le nombre de régions OCR sont vérifiés.
- L'interrupteur d'engagement ne libère plus le verrou de combat. Une lecture OCR négative ne suffit pas à déclarer le résultat disparu s'il reste visible. L'engagement ne clique pas si un placement ou un HUD de tour est détecté. Le compte à rebours Échap utilise un seul échantillon de temps. Les 24 raccourcis sont associés à leurs emplacements, indépendamment de l'ordre des entrées ; le maintien obligatoire d'Interactions reste une règle.
- Les seuils visuels, les temps de combat et la stratégie d'invocation ne sont pas recalibrés. Exécution Windows et comportement réel à vérifier séparément du contrôle de types.
