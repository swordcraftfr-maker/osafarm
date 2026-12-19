# OsaFarm 0.3.4

Prototype Rust / egui pour Windows 10/11. Utiliser uniquement sur un serveur autorisant ces actions.

## Installation
Installer Rust et Visual Studio Build Tools C++, puis lancer Lancer.cmd.

## Etat
Capture GDI en arriere-plan sans apercu, diagnostic FPS et latence, overlay BGRA/DWM valide visuellement par l'utilisateur en v0.3.2. Panneau Session compact en v0.3.4, compilation non verifiee. v0.3.3 compilee selon utilisateur. OCR, navigation et combat autonomes non implementes.

## Mode isole
Installer le jeu et OsaFarm dans une VM Windows compatible. Le clic physique de test exige que la fenetre cible soit active dans la session. Ne pas utiliser ce mode sur l'hote si vous souhaitez conserver votre souris.

Correctif v0.3.4 : erreur E0502 signalee sous Windows, corrigee en detachant le libelle de la liste des fenetres. Recompilation a confirmer.
