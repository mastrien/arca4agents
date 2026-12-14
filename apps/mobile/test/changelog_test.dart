import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/changelog.dart';
import 'package:mobile/models.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';
import 'package:mobile/updater.dart';

class _FakeChangelogStore extends ArcaStore {
  final ChangelogView response;
  final List<String?> markedVersions = [];

  _FakeChangelogStore(this.response) {
    hasUnreadChangelog = response.hasUnread;
  }

  @override
  Future<ChangelogView> changelog() async => response;

  @override
  Future<void> markChangelogSeen([String? version]) async {
    markedVersions.add(version);
    hasUnreadChangelog = false;
    notifyListeners();
  }
}

Iterable<TextSpan> _collectSpans(InlineSpan root) sync* {
  if (root is TextSpan) {
    yield root;
    for (final child in root.children ?? const <InlineSpan>[]) {
      yield* _collectSpans(child);
    }
  }
}

void main() {
  test('ChangelogView.fromJson decodifica versoes e itens', () {
    final view = ChangelogView.fromJson({
      'current_version': '0.13.2',
      'seen_version': '0.12.0',
      'has_unread': true,
      'releases': [
        {
          'version': '',
          'label': 'Próxima versão',
          'date': null,
          'unreleased': true,
          'items': [
            {'lead': 'Patch notes', 'text': 'tela no app com `Ctrl+K`'},
          ],
        },
        {
          'version': '0.13.2',
          'label': 'v0.13.2',
          'date': '2026-12-05',
          'unreleased': false,
          'items': [
            {'lead': null, 'text': 'Passar tarefas no cabeçalho'},
          ],
        },
      ],
    });

    expect(view.currentVersion, '0.13.2');
    expect(view.seenVersion, '0.12.0');
    expect(view.hasUnread, isTrue);
    expect(view.releases, hasLength(2));
    expect(view.releases[0].unreleased, isTrue);
    expect(view.releases[0].items[0].lead, 'Patch notes');
    expect(view.releases[1].date, '2026-12-05');
  });

  test('isNewerVersion valida semver estrito e rejeita entradas invalidas', () {
    expect(isNewerVersion('0.10.0', '0.9.2'), isTrue);
    expect(isNewerVersion('1.0.0-beta', '0.99.99'), isTrue);
    expect(isNewerVersion('v0.13.2', '0.13.2'), isFalse);
    expect(isNewerVersion('invalid', '0.1.0'), isFalse);
    expect(isNewerVersion('0.x.1', '0.0.0'), isFalse);
    expect(isNewerVersion('0.1.0', 'invalid'), isFalse);
  });

  testWidgets('ChangelogScreen formata codigo inline, negrito e corpo do update', (tester) async {
    const view = ChangelogView(
      currentVersion: '0.13.2',
      seenVersion: '0.12.0',
      hasUnread: true,
      releases: [
        ReleaseEntry(
          version: '',
          label: 'Próxima versão',
          date: null,
          unreleased: true,
          items: [ChangelogItem(lead: 'Patch notes', text: 'Use `arca ping` e **hooks** nativos.')],
        ),
        ReleaseEntry(
          version: '0.13.2',
          label: 'v0.13.2',
          date: '2026-12-05',
          unreleased: false,
          items: [ChangelogItem(lead: 'Cabeçalho', text: 'Botão na aba Agentes.')],
        ),
        ReleaseEntry(
          version: '0.13.0',
          label: 'v0.13.0',
          date: '2026-12-04',
          unreleased: false,
          items: [ChangelogItem(lead: null, text: 'Escolher cotas ocultas.')],
        ),
        ReleaseEntry(
          version: '0.12.0',
          label: 'v0.12.0',
          date: '2026-12-04',
          unreleased: false,
          items: [ChangelogItem(lead: null, text: 'Cota do Antigravity.')],
        ),
      ],
    );

    final update = AppUpdate(
      '0.14.0',
      'https://example.com/arca.apk',
      null,
      '- **Android:** instale `arca-0.14.0.apk`.',
    );

    await tester.pumpWidget(
      MaterialApp(
        theme: arcaTheme(Brightness.light),
        home: ChangelogScreen(
          store: ArcaStore(),
          availableUpdate: update,
          onInstallUpdate: () {},
          initialData: view,
        ),
      ),
    );

    expect(find.text('Novidades'), findsOneWidget);
    expect(find.text('Nova versão v0.14.0 disponível'), findsOneWidget);
    expect(find.text('Atualizar agora'), findsOneWidget);
    expect(find.text('em breve'), findsOneWidget);
    expect(find.text('atual'), findsOneWidget);
    expect(find.text('novo'), findsOneWidget);
    expect(find.text('05/12/2026'), findsOneWidget);

    // Marcadores Markdown nao devem aparecer literais; codigo e negrito recebem estilos proprios.
    expect(find.textContaining('`', findRichText: true), findsNothing);
    expect(find.textContaining('**', findRichText: true), findsNothing);

    final spans = tester
        .widgetList<RichText>(find.byType(RichText))
        .expand((w) => _collectSpans(w.text))
        .toList();

    expect(spans.any((s) => s.text == 'arca ping' && s.style?.fontFamily == mono), isTrue);
    expect(spans.any((s) => s.text == 'hooks' && s.style?.fontWeight == FontWeight.w600), isTrue);
    expect(spans.any((s) => s.text == 'Android:' && s.style?.fontWeight == FontWeight.w600), isTrue);
    expect(spans.any((s) => s.text == 'arca-0.14.0.apk' && s.style?.fontFamily == mono), isTrue);
    expect(tester.takeException(), isNull);
  });

  testWidgets('ChangelogScreen carrega da store e marca versao atual como lida mantendo badge novo', (tester) async {
    const view = ChangelogView(
      currentVersion: '0.13.2',
      seenVersion: '0.13.0',
      hasUnread: true,
      releases: [
        ReleaseEntry(
          version: '0.13.2',
          label: 'v0.13.2',
          date: '2026-12-05',
          unreleased: false,
          items: [ChangelogItem(lead: null, text: 'Passar tarefas no cabeçalho.')],
        ),
        ReleaseEntry(
          version: '0.13.1',
          label: 'v0.13.1',
          date: '2026-12-04',
          unreleased: false,
          items: [ChangelogItem(lead: null, text: 'Concluídas por projeto.')],
        ),
        ReleaseEntry(
          version: '0.13.0',
          label: 'v0.13.0',
          date: '2026-12-04',
          unreleased: false,
          items: [ChangelogItem(lead: null, text: 'Cotas ocultas.')],
        ),
      ],
    );
    final store = _FakeChangelogStore(view);

    await tester.pumpWidget(
      MaterialApp(
        theme: arcaTheme(Brightness.light),
        home: ChangelogScreen(store: store),
      ),
    );
    await tester.pumpAndSettle();

    expect(store.markedVersions, ['0.13.2']);
    expect(store.hasUnreadChangelog, isFalse);
    expect(find.text('atual'), findsOneWidget);
    expect(find.text('novo'), findsOneWidget);
    expect(find.textContaining('Passar tarefas', findRichText: true), findsOneWidget);
    expect(tester.takeException(), isNull);
  });
}
