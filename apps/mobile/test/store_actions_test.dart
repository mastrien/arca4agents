// O que as ações da store mandam para o núcleo e o que fazem quando ele recusa.
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/src/rust/frb_generated.dart';
import 'package:mobile/store.dart';

import 'support/fake_core.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  final core = FakeCore();
  setUpAll(() => RustLib.initMock(api: core));
  setUp(core.reset);

  test('tarefa nova devolve o id e só manda a repetição que foi escolhida', () async {
    final store = ArcaStore();
    expect(await store.addTask(title: 'Uma vez'), 7);
    expect(core.sentTo('addTask').keys, isNot(contains('repeat_every_days')));
    await store.addTask(title: 'Regar', repeatEveryDays: 3, repeatAnchor: '2026-12-22', notes: 'pouca água');
    expect(core.sentTo('addTask'), containsPair('repeat_every_days', 3));
    expect(core.sentTo('addTask'), containsPair('repeat_anchor', '2026-12-22'));
    expect(core.sentTo('addTask'), containsPair('notes', 'pouca água'));
  });

  test('uma falha vira o erro da tela, e a ação seguinte o limpa', () async {
    final store = ArcaStore();
    core.failure = 'título vazio';
    expect(await store.addTask(title: ''), isNull);
    expect(store.error, 'título vazio');
    expect(await store.deleteTask(1), isTrue);
    expect(store.error, isNull);
  });

  test('o motivo da rejeição vai sem espaços, e em branco não vai', () async {
    final store = ArcaStore();
    await store.reject(5, reason: ' já existe ');
    expect(core.sentTo('reject'), {'id': 5, 'reason': 'já existe'});
    await store.reject(5, reason: '  ');
    expect(core.sentTo('reject'), {'id': 5, 'reason': null});
  });

  test('cada mudança de projeto manda só o próprio campo', () async {
    final store = ArcaStore();
    await store.setPolicy(2, 'ALL');
    await store.setMuted(2, true);
    await store.setPrivate(2, false);
    expect(core.calls, [
      ('editProject', {'id': 2, 'policy': 'ALL'}),
      ('editProject', {'id': 2, 'muted': true}),
      ('editProject', {'id': 2, 'private': false}),
    ].map((c) => isA<CoreCall>().having((x) => x.$1, 'comando', c.$1).having((x) => x.$2, 'dados', c.$2)));
  });

  test('ligar a volta automática devolve o aviso', () async {
    final store = ArcaStore();
    expect(await store.setCartAutoReturn(true), '2 tarefas já passaram do prazo');
    expect(await store.setCartAutoReturn(false), isNull);
  });

  test('sem PC pareado, sincronizar não faz nada', () async {
    await ArcaStore().sync();
    expect(core.calls, isEmpty);
  });
}
