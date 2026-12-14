import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/changelog.dart';
import 'package:mobile/models.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';
import 'package:mobile/updater.dart';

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

  testWidgets('ChangelogScreen exibe badges atual, novo, em breve e update disponivel', (tester) async {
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
          items: [ChangelogItem(lead: 'Patch notes', text: 'Use `arca ping` nos hooks.')],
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

    final update = AppUpdate('0.14.0', 'https://example.com/arca.apk', null, 'Notas da nova versão.');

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
    expect(find.text('Notas da nova versão.'), findsOneWidget);
    expect(find.text('Atualizar agora'), findsOneWidget);
    expect(find.text('em breve'), findsOneWidget);
    expect(find.text('atual'), findsOneWidget);
    expect(find.text('novo'), findsOneWidget);
    expect(find.text('05/12/2026'), findsOneWidget);
    expect(find.textContaining('arca ping', findRichText: true), findsOneWidget);
    expect(tester.takeException(), isNull);
  });
}
