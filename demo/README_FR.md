# leaf - Démo des fonctionnalités

**leaf** est un prévisualiseur Markdown en terminal avec coloration syntaxique, rendu LaTeX, diagrammes Mermaid, visionneuse de diffs Git, support de thèmes et navigation interactive.

## Fonctionnalités interactives

### Mode Watch

**leaf** peut surveiller votre fichier et recharger automatiquement l'aperçu lors de modifications. La barre de statut affiche un indicateur "reloaded" lorsque le fichier est mis à jour. La position de défilement est préservée.

- Appuyez sur `w` ou `Ctrl+W` pour activer/désactiver le mode watch
- Appuyez sur `r` ou `Ctrl+R` pour recharger manuellement le fichier
- Utilisez le flag `--watch` au démarrage : `leaf --watch fichier.md`

Source: [demo-watch-mode.md](sources/demo-watch-mode.md)

![Mode Watch](images/demo-watch-mode.png)

### Ouverture dans un éditeur

Ouvrez rapidement le fichier courant dans votre éditeur externe préféré sans quitter **leaf**. Au retour, le fichier est automatiquement rechargé avec les dernières modifications.

- Appuyez sur `Ctrl+E` pour ouvrir dans l'éditeur configuré
- Appuyez sur `Shift+E` pour choisir un éditeur (nano, vim, nvim, hx, code, subl, emacs, etc.)
- Utilisez le flag `--editor` au démarrage : `leaf --editor vim fichier.md`
- Ajoutez `{$line}` dans le réglage `editor` pour ouvrir à la ligne visible : `editor = 'nvim +{$line}'`

Source: [demo-open-editor.md](sources/demo-open-editor.md)

![Ouverture éditeur](images/demo-open-editor.png)

### Sélecteur de fichiers

Parcourez et ouvrez des fichiers Markdown sans quitter **leaf**. Deux modes sont disponibles : un sélecteur fuzzy pour rechercher rapidement par nom, et un navigateur de dossiers pour parcourir l'arborescence.

- Appuyez sur `Ctrl+P` pour le sélecteur fuzzy
- Appuyez sur `Shift+P` pour le navigateur de dossiers
- Utilisez le flag `--picker` au démarrage : `leaf --picker`
- Démarrez avec un filtre : `leaf motcle` ou `leaf --fuzzy motcle`

Source: [demo-file-picker.md](sources/demo-file-picker.md)

![Sélecteur de fichiers](images/demo-file-picker.png)

### Historique des fichiers

Rouvrez vos fichiers récents depuis un sélecteur, du plus récent au plus ancien. L'historique est désactivé par défaut : définissez `file-history-length` dans `config.toml` pour l'activer.

- Appuyez sur `Ctrl+H` pour ouvrir l'historique
- Utilisez le flag `--history` au démarrage : `leaf --history`
- Utilisez `leaf --last` pour rouvrir le dernier fichier

Source: [demo-file-history.md](sources/demo-file-history.md)

![Historique des fichiers](images/demo-file-history.png)

### Table des matières

Une barre latérale affiche la structure des titres du document pour une navigation rapide. **leaf** normalise intelligemment les niveaux de titres et met en surbrillance la section actuellement visible.

- Appuyez sur `t` pour afficher/masquer la table des matières
- Appuyez sur `1-9` pour sauter directement à un titre, `0` puis `1-9` pour compter depuis la fin
- Appuyez sur `Shift+J`/`Shift+K` pour vous déplacer dans la barre latérale, `<`/`>` pour la redimensionner
- Cliquez sur une entrée pour y aller

Source: [demo-toc-sidebar.md](sources/demo-toc-sidebar.md)

![Table des matières](images/demo-toc-sidebar.png)

### Recherche

Recherche plein texte avec surlignage visuel de toutes les correspondances. Naviguez entre les résultats avec un compteur affiché dans la barre de statut.

- Appuyez sur `/` ou `Ctrl+F` pour lancer la recherche
- Appuyez sur `n` pour aller au résultat suivant
- Appuyez sur `Shift+N` pour aller au résultat précédent

Source: [demo-search.md](sources/demo-search.md)

![Recherche](images/demo-search.png)

### Numéros de ligne et accès direct

Numérotez les lignes du document et allez directement à l'une d'elles.

- Appuyez sur `Shift+L` pour afficher/masquer les numéros
- Appuyez sur `Ctrl+L` ou `:`, tapez un numéro, puis `Enter`
- Définissez `main-line-numbers = true` pour toujours les afficher

Source: [demo-goto-line.md](sources/demo-goto-line.md)

![Numéros de ligne et accès direct](images/demo-goto-line.png)

### Liens

Ouvrez ou copiez les liens à la souris ou au clavier. L'adresse du lien sélectionné s'affiche dans la barre de statut.

- Appuyez sur `x` / `Shift+X` pour sélectionner le lien suivant / précédent
- Appuyez sur `Ctrl+O` pour ouvrir le lien sélectionné, `Enter` pour le copier
- `Ctrl+Clic` pour ouvrir, double-clic pour copier

Source: [demo-links.md](sources/demo-links.md)

![Liens](images/demo-links.png)

### Copie des blocs de code

Sélectionnez un bloc de code et copiez son contenu, sans le cadre ni les numéros de ligne.

- Appuyez sur `y` ou `c` pour sélectionner le bloc suivant, `Shift+Y` ou `Shift+C` pour le précédent
- Appuyez sur `Enter` pour copier le bloc sélectionné
- Appuyez sur `Ctrl+Y` pour copier le premier bloc visible, ou double-cliquez sur un bloc

Source: [demo-code-copy.md](sources/demo-code-copy.md)

![Copie des blocs de code](images/demo-code-copy.png)

### Chemin du fichier

Affichez et copiez le chemin du fichier courant.

- Appuyez sur `p` pour ouvrir la fenêtre
- Appuyez sur `Shift+R` pour copier le chemin relatif, `Shift+A` pour le chemin absolu

Source: [demo-path-copy.md](sources/demo-path-copy.md)

![Chemin du fichier](images/demo-path-copy.png)

### Navigation

Naviguez dans les documents avec les raccourcis clavier ou la souris. La barre de défilement à droite supporte le clic et le glisser-déposer pour un positionnement rapide.

- `j`/`k` ou flèches : défiler ligne par ligne
- `d`/`u`, `f`/`b`, Espace ou PageDown/PageUp : défiler par page (distance réglable avec `page-scroll-size`)
- `g`/`Shift+G` ou Home/End : aller au début/fin
- Molette de la souris : défilement de 3 lignes par cran
- Barre de défilement : cliquez et glissez pour naviguer rapidement

Source: [demo-navigation.md](sources/demo-navigation.md)

![Navigation](images/demo-navigation.png)

### Visionneuse de diffs Git

Lisez les diffs Git avec coloration syntaxique, affichage unifié ou côte à côte, arborescence des fichiers et aperçus avant/après.

- `leaf --diff` : modifications en cours, `leaf --diff cached` : modifications indexées
- `leaf --diff main..feature` : comparer deux références
- `leaf changes.patch` ou `git show HEAD | leaf` : ouvrir un patch
- Appuyez sur `n` / `Shift+N` pour changer de fichier, `v` pour changer d'affichage, `t` pour l'arborescence, `p` pour l'aperçu

Source: [demo-git-diff.patch](sources/demo-git-diff.patch)

![Diff Git](images/demo-git-diff.png)

![Diff Git, côte à côte](images/demo-git-diff-split.png)

**Et aussi :**
- **Mise à jour automatique** : lancez `leaf --update` pour vérifier et installer la dernière version depuis GitHub avec vérification SHA256
- **Support stdin** : envoyez du Markdown via un pipe avec `echo '# Bonjour' | leaf` (jusqu'à 8 Mo)
- **Barre de statut** : affiche le nom du fichier, l'indicateur watch, le statut de recherche et le pourcentage de défilement
- **Modal d'aide** : appuyez sur `?` pour afficher tous les raccourcis clavier organisés par catégorie
- **Copie de texte** : double-clic pour copier un mot, `Ctrl+Double-clic` pour copier une ligne
- **Capture de la souris** : appuyez sur `Shift+M` pour laisser le terminal gérer la souris et la sélection

## Rendu Markdown

### LaTeX / Math

**leaf** rend les formules mathématiques directement dans le terminal — une fonctionnalité rare pour un viewer en terminal. Les formules inline avec `$...$` et les formules en bloc avec `$$...$$` sont converties en symboles Unicode.

Supporté : fractions, exposants, indices, lettres grecques, racines, et plus encore. Les blocs de code en langage `latex` ou `tex` sont également rendus.

Source: [demo-latex-render.md](sources/demo-latex-render.md)

![Rendu LaTeX](images/demo-latex-render.png)

### Diagrammes Mermaid

**leaf** rend les diagrammes Mermaid en ASCII art visuel directement dans le terminal. Les flowcharts, diagrammes de séquence et pie charts sont convertis depuis leurs définitions textuelles en représentations avec caractères de dessin. Les types de diagrammes non supportés affichent le source avec coloration syntaxique.

Source: [demo-mermaid-render.md](sources/demo-mermaid-render.md)

![Diagrammes Mermaid](images/demo-mermaid-render.png)

### Blocs de code avec coloration syntaxique

Les blocs de code sont affichés dans un cadre décoratif avec le label du langage et des numéros de ligne. La coloration syntaxique supporte plus de 40 langages (Rust, Python, JavaScript, TypeScript, Go, C/C++, Java, etc.) via la bibliothèque syntect.

Les blocs de code s'adaptent à la largeur du terminal avec un retour à la ligne intelligent.

Source: [demo-code-syntax.md](sources/demo-code-syntax.md)

![Blocs de code](images/demo-code-syntax.png)

### Tableaux

Les tableaux Markdown sont rendus avec des bordures Unicode et un alignement des colonnes (gauche, centre, droite). Les cellules supportent le code inline et les formules LaTeX. Les tableaux s'adaptent à la largeur disponible du terminal.

Source: [demo-table-render.md](sources/demo-table-render.md)

![Tableaux](images/demo-table-render.png)

### Callouts

Les alertes GitHub et les callouts Obsidian sont rendus avec une icône et une couleur par type. Les titres sont personnalisables et les callouts peuvent être imbriqués.

Source: [demo-callouts.md](sources/demo-callouts.md)

![Callouts](images/demo-callouts.png)

### Listes de tâches

Les listes de tâches GitHub sont rendues avec des cases à cocher, à tous les niveaux.

Source: [demo-task-list.md](sources/demo-task-list.md)

![Listes de tâches](images/demo-task-list.png)

### Surlignage et balises HTML

Surlignez du texte avec `==texte==`. Les balises HTML courantes sont rendues avec leur style : `<b>`, `<i>`, `<s>`, `<u>`, `<mark>`, `<code>` et `<br>`.

Source: [demo-inline-html.md](sources/demo-inline-html.md)

![Surlignage et balises HTML](images/demo-inline-html.png)

### Notes de bas de page

Les références sont affichées en exposant et les notes sont regroupées à la fin du document.

Source: [demo-footnotes.md](sources/demo-footnotes.md)

![Notes de bas de page](images/demo-footnotes.png)

### Listes de définitions

Un terme suivi de lignes commençant par `:` est rendu comme une liste de définitions.

Source: [demo-definition-list.md](sources/demo-definition-list.md)

![Listes de définitions](images/demo-definition-list.png)

### Frontmatter

Les métadonnées YAML en tête de fichier sont rendues en tableau pleine largeur : horizontal s'il y a peu de clés, vertical à partir de 5.

Source: [demo-frontmatter.md](sources/demo-frontmatter.md)

![Frontmatter](images/demo-frontmatter.png)

### Retours à la ligne simples

Les retours à la ligne simples d'un paragraphe sont conservés par défaut. Fusionnez-les pour adapter le texte à la largeur du terminal.

- Appuyez sur `Shift+B` pour les conserver ou les fusionner
- Définissez `keep-soft-breaks = false` pour toujours les fusionner

Source: [demo-soft-breaks.md](sources/demo-soft-breaks.md)

![Retours conservés](images/demo-soft-breaks.png)

![Retours fusionnés](images/demo-soft-breaks-joined.png)

**Et aussi :**
- **Blockquotes** : imbrication multi-niveaux avec marqueurs verticaux, texte en italique, peut contenir des listes et du code
- **Listes imbriquées** : puces Unicode par niveau (puce, cercle, triangle), couleurs distinctes, listes ordonnées avec numérotation
- **Titres** : H1 souligné avec double ligne, H2 avec ligne simple, H3 en gras, H4+ avec couleurs distinctes
- **Formatage inline** : **gras**, *italique*, ~~barré~~, `code inline`, liens avec préfixe `#`

## Thèmes et configuration

### Sélecteur de thèmes

Choisissez parmi 4 thèmes intégrés avec prévisualisation en temps réel pendant la navigation. Chaque thème s'applique à l'interface, aux éléments Markdown et à la coloration syntaxique simultanément.

- Appuyez sur `Shift+T` pour ouvrir le sélecteur de thèmes
- Thèmes disponibles : Arctic, Forest, Ocean Dark, Solarized Dark
- Appuyez sur `Esc` pour annuler et restaurer le thème d'origine
- Utilisez le flag `--theme` au démarrage : `leaf --theme forest fichier.md`

Source: [demo-theme-picker.md](sources/demo-theme-picker.md)

![Sélecteur de thèmes](images/demo-theme-picker.png)

### Thèmes personnalisés

Créez un fichier TOML qui hérite d'un thème intégré et remplace certaines couleurs. Cet exemple utilise [gruvbox.toml](../gruvbox.toml).

- Utilisez `--theme` avec un fichier : `leaf --theme gruvbox.toml fichier.md`
- Ou placez-le dans `~/.config/leaf/themes/` et utilisez son nom : `leaf --theme gruvbox fichier.md`

Source: [demo-custom-theme.md](sources/demo-custom-theme.md)

![Thèmes personnalisés](images/demo-custom-theme.png)

### Configuration

Définissez vos réglages par défaut dans `config.toml` : thème, éditeur, largeur du contenu, barre latérale, numéros de ligne, puces, barre de défilement, etc. Tous les réglages sont dans [config.toml](../config.toml).

- `leaf --config` : ouvrir le fichier de configuration dans votre éditeur
- `leaf --config reset` : restaurer les valeurs par défaut

Source: [demo-configuration.md](sources/demo-configuration.md)

![Configuration](images/demo-configuration.png)

## Ligne de commande

### Mode inline

Affichez le Markdown directement sur stdout, sans l'interface interactive.

- `leaf --inline fichier.md` : afficher en couleurs
- `leaf --inline plain fichier.md` : afficher sans couleurs
- `leaf --inline ansi:60 fichier.md` : forcer les couleurs et une largeur
- Comme aperçu fzf : `fzf --preview 'leaf --inline ansi {}'`

Source: [demo-inline-mode.md](sources/demo-inline-mode.md)

![Mode inline](images/demo-inline-mode.png)

### Autres types de fichiers

Ouvrez n'importe quel fichier depuis la ligne de commande. Les fichiers de code ont la coloration syntaxique, les fichiers texte sont rendus comme du Markdown.

- Ouvrir un fichier : `leaf main.py`
- Ajouter des types au sélecteur de fichiers : `extras = ["txt", "py", "json"]`

Source: [demo-extra-files.py](sources/demo-extra-files.py)

![Autres types de fichiers](images/demo-extra-files.png)

**Et aussi :**
- **Complétion du shell** : lancez `leaf --auto-complete` pour bash, zsh, fish, Nushell et PowerShell
- **Largeur du contenu** : limitez-la avec `leaf --width 100 fichier.md`
- **Dossiers** : `leaf docs/` ouvre le sélecteur de fichiers dans un dossier
