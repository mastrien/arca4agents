import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mobile/models.dart';
import 'package:mobile/screens.dart';
import 'package:mobile/store.dart';
import 'package:mobile/theme.dart';

Map<String, dynamic> _boardJson({
  bool? privateDefault,
  List<Map<String, dynamic>> projects = const [],
}) =>
    {
      'today': '2026-12-21',
      'shelf': const [],
      'cart': const [],
      'done': const [],
      'sessions': const [],
      'suggestions': const [],
      'pending_decisions': const [],
      'projects': projects,
      'upcoming_soon': const [],
      'window_minutes': 10,
      'private_default': ?privateDefault,
    };

class _FakeProjectsStore extends ArcaStore {
  final List<Map<String, dynamic>> _projects;
  final List<(int, bool)> privateToggles = [];
  final List<(String, String, bool?)> addedProjects = [];
  bool _isPrivateDefault;

  _FakeProjectsStore({
    List<Map<String, dynamic>>? projects,
    bool privateDefault = false,
  })  : _projects = projects ?? [],
        _isPrivateDefault = privateDefault {
    _syncBoard();
  }

  void _syncBoard() {
    board = Board.fromJson(_boardJson(privateDefault: _isPrivateDefault, projects: _projects));
  }

  @override
  Future<void> reload() async {
    _syncBoard();
    notifyListeners();
  }

  @override
  Future<bool> setPrivateDefault(bool enabled) async {
    _isPrivateDefault = enabled;
    await reload();
    return true;
  }

  @override
  Future<bool> setPrivate(int id, bool isPrivate) async {
    privateToggles.add((id, isPrivate));
    for (final p in _projects) {
      if (p['id'] == id) p['private'] = isPrivate;
    }
    await reload();
    return true;
  }

  @override
  Future<bool> addProject(String name, String policy, {bool? isPrivate}) async {
    addedProjects.add((name, policy, isPrivate));
    _projects.add({
      'id': _projects.length + 10,
      'name': name,
      'policy': policy,
      'shelf': 0,
      'cart': 0,
      'done': 0,
      'muted': false,
      'private': isPrivate ?? _isPrivateDefault,
    });
    await reload();
    return true;
  }
}

Widget _wrapWithOpenProjects(ArcaStore store) => MaterialApp(
      theme: arcaTheme(Brightness.light),
      home: Builder(
        builder: (context) => Scaffold(
          body: Center(
            child: ElevatedButton(
              onPressed: () => openProjects(context, store),
              child: const Text('Abrir'),
            ),
          ),
        ),
      ),
    );

void main() {
  test('ProjectView e Board fazem parsing retrocompatível de privacidade', () {
    final legacyProject = ProjectView.fromJson({
      'id': 1,
      'name': 'legado',
      'policy': 'OWN',
      'shelf': 1,
      'cart': 0,
      'done': 2,
    });
    expect(legacyProject.private, isFalse);

    final legacyBoard = Board.fromJson(_boardJson());
    expect(legacyBoard.privateDefault, isFalse);

    final modernBoard = Board.fromJson(_boardJson(
      privateDefault: true,
      projects: [
        {'id': 2, 'name': 'pessoal', 'policy': 'OWN', 'shelf': 0, 'cart': 1, 'done': 0, 'muted': false, 'private': true},
      ],
    ));
    expect(modernBoard.privateDefault, isTrue);
    expect(modernBoard.projects.single.private, isTrue);
  });

  testWidgets('Tela de projetos alterna Privado por padrão, privacidade por projeto e criação herdada', (tester) async {
    final store = _FakeProjectsStore(
      privateDefault: false,
      projects: [
        {'id': 1, 'name': 'publico', 'policy': 'OWN', 'shelf': 1, 'cart': 0, 'done': 0, 'muted': false, 'private': false},
        {'id': 2, 'name': 'pessoal', 'policy': 'ALL', 'shelf': 0, 'cart': 2, 'done': 0, 'muted': false, 'private': true},
      ],
    );

    await tester.pumpWidget(_wrapWithOpenProjects(store));
    await tester.tap(find.text('Abrir'));
    await tester.pumpAndSettle();

    // Badge de privado visível apenas no projeto privado.
    expect(find.text('privado'), findsOneWidget);
    expect(find.text('Privado por padrão'), findsOneWidget);

    // Ativa o padrão global "Privado por padrão".
    await tester.tap(find.byType(Switch));
    await tester.pumpAndSettle();
    expect(store.board!.privateDefault, isTrue);

    // Abre o menu do projeto público e marca como privado.
    await tester.tap(find.byTooltip('Opções').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Tornar privado (invisível no MCP)'));
    await tester.pumpAndSettle();
    expect(store.privateToggles, [(1, true)]);
    expect(find.text('privado'), findsNWidgets(2));

    // Novo projeto herda Privado por padrão marcado no diálogo.
    await tester.tap(find.byTooltip('Novo projeto'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'financas');
    await tester.tap(find.text('Criar'));
    await tester.pumpAndSettle();
    expect(store.addedProjects, [('financas', 'OWN', true)]);
  });
}
