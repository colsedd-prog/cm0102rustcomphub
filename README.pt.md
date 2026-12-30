*[English version](README.md)*

# Competition Hub

O Championship Manager 01/02 em Rust, com as competições em arquivos que você pode editar.

No jogo original, as ligas e copas ficam dentro do exe, e mudar uma é remendar código de máquina. Aqui cada uma é um arquivo que você abre, muda, passa para os amigos e joga, com um editor para isso.

## O jogo e o editor: você precisa dos dois

Isto não é só um editor. São **dois programas que trabalham juntos**:

| | O que faz |
|---|---|
| **O jogo** (`cm0102-hub-64.exe` ou `cm0102-hub.exe`) | O CM 01/02 reescrito em Rust, em 64 e 32 bits, com as correções, as opções do NickPatcher e os Rust Tweaks. O motor dele lê as competições de arquivos. |
| **O editor** (`cm0102-hub-editor.exe`) | Escreve esses arquivos: regras, calendário, linhas da tabela, menus, países novos. |

**Os arquivos só funcionam neste jogo.** No `cm0102.exe` original, com ou sem patch, as competições estão dentro do código e nada lê os arquivos: o que você editar não aparece lá. Dá para jogar sem nunca abrir o editor, mas não dá para usar o editor sem este jogo.

Cada versão traz os dois juntos e pode corrigir um ou outro. Atualize sempre os três programas e a pasta `catalogo` juntos.

![O editor de competições](docs/images/editor/04-catalogue-competition.png)

- **Um editor de competições.** Regras, clubes, fases, datas, prêmios, cartões, janelas de transferência, acesso e rebaixamento.
- **Um catálogo com 1.107 competições**: 218 países, as copas continentais e as seleções, em 33 formatos e de várias épocas. [A lista inteira](docs/pt/catalogue/README.md).
- **Países jogáveis novos**, com os clubes que a sua base já tem.
- **Linhas e símbolos na tabela**: campeão, classificado, repescagem, rebaixado, nas cores que você quiser.
- **O seu menu de competições**, com submenus.
- **Um gerador de calendário**, e cada data aberta para o ajuste manual.
- **Um editor dentro do jogo**, para jogadores, comissão técnica e clubes, que desfaz o que foi feito.
- **NickPatcher e Rust Tweaks dentro do jogo**: mais de 150 opções em duas telas, todas desligadas até você querer.
- **32 e 64 bits**, do mesmo código-fonte. Sem DLL, sem CD, sem registro, sem instalador.

> [!WARNING]
> **Esta é uma primeira versão, e vai ter erros.** Um jogo de regras livres tem muito mais combinações do que alguém consegue testar sozinho. Salve sempre e em mais de um arquivo, teste um formato novo numa carreira de teste antes, e [conte o que quebrou](#precisa-de-quem-teste).

## A sua base precisa ter os times

O catálogo traz as **regras** de uma competição: formato, datas, quem sobe e quem cai. Ele não traz times. O jogo procura os times na sua pasta `Data`, e só consegue disputar uma competição cujos times estejam lá, com os nomes certos.

- **Nada novo vem ligado.** O jogo disputa as competições que a sua base tem. O que você quiser do catálogo, você escolhe.
- Antes de usar uma, a página dela diz quantos times a sua base tem para ela e quais não encontrou.
- Quando faltam times, o jogo completa a divisão com outros ou deixa a competição de fora naquela temporada.
- Você pode usar o arquivo como está ou mudar para caber na sua base: menos times, outros times, outro formato.

**O Brasil é um exemplo.** As 99 competições de 2026 estão mapeadas, mas só vêm ligadas as que as bases da comunidade têm: as Séries A a D, a Copa do Brasil, a Supercopa e doze estaduais. As divisões de baixo dos estados e os estados menores estão lá, desligados. Ligue um quando a sua base tiver os times dele, e olhe o calendário: muitos campeonatos juntos o enchem.

## Linhas e símbolos na tabela

O jogo original marca campeão, acesso e queda numa cor só. Aqui cada linha tem nome, letras, cor e traço, e o editor desenha a tabela como o jogo vai mostrar. Comece por um conjunto pronto e mude o que quiser.

| Liga europeia | Liga brasileira |
|---|---|
| ![Liga europeia](docs/images/lines-europe.png) | ![Liga brasileira](docs/images/lines-brazil.png) |
| **C** campeão, **CL** Champions League, **U** Copa da UEFA, **R** rebaixado | **C**, **L** Libertadores, **PL** fase preliminar, **S** Sul-Americana, **R** |

| Acesso e queda | Uma linha de perto |
|---|---|
| ![Acesso e queda](docs/images/lines-promotion.png) | ![Uma linha](docs/images/lines-edit.png) |

A linha só mostra. Quem sobe e quem cai é dito pelas regras da liga, e o editor avisa quando as duas não combinam. Uma carreira já começada também mostra as linhas novas.

## O menu do seu jeito

| Por continente | Inglaterra, com as copas num submenu | Brasil, com os estaduais à parte |
|---|---|---|
| ![Por continente](docs/images/menus-continents.png) | ![Inglaterra](docs/images/menus-england.png) | ![Brasil](docs/images/menus-brazil.png) |

## Países jogáveis novos

Clique no **+** ao lado do país. Comece do conjunto pronto do catálogo, das regras de outro país ou do zero, com os clubes da sua base. Tudo fica [numa tela só](docs/COMPETITION_EDITOR.md#new-competition-and-new-nation): competições, clubes, calendário, dinheiro e as regras do país.

![Romênia, do catálogo](docs/images/editor/08-new-nation.png)

É a parte mais nova e a que mais precisa de teste: um país pequeno pode não ter clubes ou jogadores para o formato escolhido.

## O calendário: gere, depois ajuste

Diga quando a temporada começa e acaba, os dias da semana, o descanso entre as rodadas e o que evitar. O gerador mostra a temporada num mapa do ano. Nada muda até você aceitar, e depois cada rodada pode ser mudada à mão: data, dia da semana, horário e jogos na TV.

| O gerador e a prévia | Os ajustes dele | O que ele evita, e as datas à mão |
|---|---|---|
| ![Prévia](docs/images/calendar-made.png) | ![Ajustes](docs/images/calendar-settings.png) | ![Conflitos](docs/images/calendar-clash.png) |

[O editor inteiro, tela por tela](docs/COMPETITION_EDITOR.md) (em inglês), no modo claro e no escuro.

## NickPatcher, dentro do jogo

**O NickPatcher tradicional não funciona neste exe.** Ele muda bytes em endereços fixos do `cm0102.exe` original, e aqui o código é outro: esses endereços não guardam a mesma coisa. Não o rode sobre estes exes.

Por isso as opções dele vieram para dentro do jogo: são **131**, numa tela só delas, para cada um configurar como quiser. Não há exe para remendar: é ligar e desligar.

Todas essas ideias são do **Nick** ([nckstwrt/CM0102Patcher](https://github.com/nckstwrt/CM0102Patcher)), com os patches do Saturn e do Tapani que ele traz. Elas mudaram o jeito de esta comunidade jogar. Reescrevemos cada uma a partir do que ela faz; nenhum código dele foi copiado. Obrigado, Nick.

| Onde ficam | Começo da carreira | Nomes, países e ligas |
|---|---|---|
| ![Game Settings](docs/images/game-settings.png) | ![NickPatcher](docs/images/nickpatcher-career.png) | ![NickPatcher](docs/images/nickpatcher-names.png) |

- **Começar em qualquer ano**, com os pacotes de 2020 a 2026 e o Saturn v1 a v9.
- **Nove no banco e cinco trocas**, em tudo ou país por país.
- **As janelas de hoje** em 27 países, mais empréstimos e mais longos.
- **Sem visto de trabalho** e sem limite de estrangeiros, em tudo ou por país.
- **Dirigir qualquer clube**, ver todas as vagas, pedir qualquer emprego.
- **Regens do Tapani**, correções dos regens, atributos acima de 20.
- **O que se vê**: atributos em cores ou estrelas, atributos ocultos, finanças de qualquer clube, busca melhor.

## Rust Tweaks, dentro do jogo

Os [Rust Tweaks](https://github.com/CM0102-Rust/CM0102-Rust-Tweaks) mexem em como o mundo do jogo vive. São **26 recursos** com 85 ajustes finos, para carreiras de décadas.

| Regens | Jogadores cinzentos |
|---|---|
| ![Regens](docs/images/rust-tweaks-regens.png) | ![Grey players](docs/images/rust-tweaks-grey.png) |

- **Regens**: um dia só no ano, clube para todo jovem, a chance de cada idade, nomes do próprio país, e os bons em clubes do nível deles.
- **Jogadores cinzentos** do nível do clube, que você pode efetivar.
- **Como os jogadores evoluem**, e o que acontece com quem ninguém quer.
- **Empréstimos** com sentido: o clube empresta o jovem para onde ele vai jogar.
- **Público** que segue os resultados, e **estádio** que cresce quando enche.
- **Clubes que se profissionalizam**, pela divisão ou pela reputação.
- **Propostas de emprego por mérito**, e qualquer seleção desde o primeiro dia.

Tudo vem desligado. [Cada opção, uma por uma](docs/pt/OPTIONS.md).

## Instalar

Você precisa de uma pasta do CM 01/02 que funcione (3.9.68) e do Windows 10 ou 11.

1. Baixe o zip em [Releases](../../releases) e extraia na pasta do jogo, junto do `cm0102.exe`. Nenhum arquivo do seu jogo é trocado.
2. Abra o `cm0102-hub-64.exe`. Se não abrir no seu PC, use o `cm0102-hub.exe`: o mesmo jogo, em 32 bits.
3. Para editar competições, abra o `cm0102-hub-editor.exe`, salve e comece uma carreira nova.

Ele usa a base da sua pasta `Data`.

## Precisa de quem teste

O que mais ajuda:

- uma carreira de várias temporadas com um formato do catálogo: cada temporada começa, termina e manda os clubes certos para cima e para baixo?
- um país feito por você;
- a sua base preferida, com as ligas que você sempre joga.

Abra uma [issue](../../issues) com a versão, a base, as ligas escolhidas, a data no jogo e o arquivo `ddraw.log`. Um save de pouco antes do problema vale mais que qualquer descrição.

## Como foi feito

O código do jogo foi lido no exe original e escrito de novo em Rust, rotina por rotina, cada uma comparada com a original com o jogo rodando. Esse trabalho é o projeto [CM0102](https://github.com/CM0102-Rust/CM0102), cujas versões ficam o mais perto possível do original. O Competition Hub é a versão em que as competições podem ser editadas.

O código-fonte está sob a [licença MIT](LICENSE). O Championship Manager 01/02 é da Sports Interactive e da Eidos; este é um projeto de fãs, e nada dos dados do jogo está aqui.
