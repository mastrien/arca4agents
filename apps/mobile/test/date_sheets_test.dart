// Os formulários de aniversário e de data: o que cada um manda para o núcleo.
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/src/rust/frb_generated.dart';
import 'package:mobile/store.dart';

import 'support/fake_core.dart';
import 'support/pump.dart';

void main() {
  final core = FakeCore();
  setUpAll(() => RustLib.initMock(api: core));
  setUp(core.reset);

  Future<void> openBirthday(WidgetTester tester, {Map<String, Object?>? existing}) async {
    useTallScreen(tester);
    final store = ArcaStore();
    await store.reload();
    await openFrom(tester, (context) => showBirthdaySheet(context, store, existing: existing == null ? null : BirthdayView.fromJson(existing)));
  }

  Future<void> openDate(WidgetTester tester, {Map<String, Object?>? existing}) async {
    useTallScreen(tester);
    final store = ArcaStore();
    await store.reload();
    await openFrom(tester, (context) => showTrackedDateSheet(context, store, existing: existing == null ? null : UpcomingItemView.fromJson(existing)));
  }

  group('aniversário', () {
    testWidgets('novo: só manda o que foi preenchido e fecha', (tester) async {
      await openBirthday(tester);
      expect(find.text('Apagar'), findsNothing);
      await fillField(tester, 'Nome', ' Ana ');
      await fillField(tester, 'Data', '5/3');
      await tapText(tester, 'Salvar');
      expect(core.sentTo('addBirthday'), {'name': 'Ana', 'month': 3, 'day': 5});
      expect(find.text('Novo aniversário'), findsNothing);
    });

    testWidgets('novo: aceita as datas com ano e um grupo que já existe', (tester) async {
      core.datesJson['birthdays'] = [birthday(1, 'Beto', 'Amigos')];
      for (final date in ['05/03/1990', '1990-03-05']) {
        await openBirthday(tester);
        await fillField(tester, 'Nome', 'Ana');
        await fillField(tester, 'Data', date);
        await tapText(tester, 'Amigos');
        await fillField(tester, 'Nota (opcional)', 'chá');
        await tapText(tester, 'Salvar');
        expect(core.sentTo('addBirthday'), {'name': 'Ana', 'group': 'Amigos', 'month': 3, 'day': 5, 'year': 1990, 'note': 'chá'});
      }
    });

    testWidgets('data em outro formato não é enviada', (tester) async {
      await openBirthday(tester);
      await fillField(tester, 'Nome', 'Ana');
      await fillField(tester, 'Data', 'março');
      await tapText(tester, 'Salvar');
      expect(find.text('Use o formato DD/MM ou DD/MM/AAAA.'), findsOneWidget);
      expect(core.calls, isEmpty);
    });

    testWidgets('edição: campo vazio apaga o valor', (tester) async {
      await openBirthday(tester, existing: birthday(4, 'Ana', 'Família', year: 1990, note: 'chá'));
      await fillField(tester, 'Data', '06/03');
      await fillField(tester, 'Grupo', '');
      await fillField(tester, 'Nota (opcional)', '');
      await tapText(tester, 'Salvar');
      expect(core.sentTo('editBirthday'), {'id': 4, 'name': 'Ana', 'group': '', 'month': 3, 'day': 6, 'year': 0, 'note': ''});
    });

    testWidgets('se o núcleo recusa, mostra o erro e deixa tentar de novo', (tester) async {
      await openBirthday(tester, existing: birthday(4, 'Ana', 'Família'));
      core.failure = 'banco ocupado';
      await tapText(tester, 'Apagar');
      expect(find.text('banco ocupado'), findsOneWidget);
      await tapText(tester, 'Apagar');
      expect(core.sentTo('deleteBirthday'), {'id': 4});
      expect(find.text('Editar aniversário'), findsNothing);
    });
  });

  group('data', () {
    testWidgets('nova: atalho de data e projeto, sem os silenciados', (tester) async {
      core.boardJson['projects'] = [project('casa'), project('antigo', muted: true)];
      await openDate(tester);
      expect(find.text('antigo'), findsNothing);
      await fillField(tester, 'Título', 'Vistoria');
      await tapText(tester, '+7d');
      await tapText(tester, 'casa');
      await tapText(tester, 'Salvar');
      expect(core.sentTo('addTrackedDate'), {'title': 'Vistoria', 'date': '+7d', 'project': 'casa'});
    });

    testWidgets('edição: tira o projeto e troca a nota', (tester) async {
      core.boardJson['projects'] = [project('casa')];
      await openDate(tester, existing: upcoming(2, 'event', 'Consulta', 3, project: 'casa', note: 'antiga'));
      await tapText(tester, 'Sem projeto');
      await fillField(tester, 'Nota (opcional)', 'nova');
      await tapText(tester, 'Salvar');
      expect(core.sentTo('editTrackedDate'), {'id': 2, 'title': 'Consulta', 'date': '2026-12-25', 'project': '', 'note': 'nova'});
    });

    testWidgets('dispensar apaga a data', (tester) async {
      await openDate(tester, existing: upcoming(2, 'event', 'Consulta', 3));
      await tapText(tester, 'Dispensar');
      expect(core.sentTo('deleteTrackedDate'), {'id': 2});
    });
  });
}
