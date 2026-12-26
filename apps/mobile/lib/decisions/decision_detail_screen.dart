import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'badges.dart';
import 'image_attachment.dart';
import 'mermaid_diagram.dart';

/// Tela de detalhes e resposta para uma decisão (alternativas, aprovação, anexos e histórico ADR).
class DecisionDetailScreen extends StatefulWidget {
  final ArcaStore store;
  final int decisionId;

  const DecisionDetailScreen({super.key, required this.store, required this.decisionId});

  @override
  State<DecisionDetailScreen> createState() => _DecisionDetailScreenState();
}

class _DecisionDetailScreenState extends State<DecisionDetailScreen> {
  DecisionView? _detail;
  bool _loading = true;
  bool _saving = false;
  bool _editing = false;
  String? _error;
  final List<String> _selected = [];
  final TextEditingController _notesController = TextEditingController();

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void didUpdateWidget(covariant DecisionDetailScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.decisionId != widget.decisionId) {
      _load();
    }
  }

  @override
  void dispose() {
    _notesController.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final d = await widget.store.getDecision(widget.decisionId);
      if (!mounted) return;
      setState(() {
        _show(d);
        _loading = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _loading = false;
      });
    }
  }

  void _toggleOption(DecisionOption opt, bool allowMultiple) {
    setState(() {
      if (allowMultiple) {
        if (_selected.contains(opt.id)) {
          _selected.remove(opt.id);
        } else {
          _selected.add(opt.id);
        }
      } else {
        if (_selected.contains(opt.id)) {
          _selected.clear();
        } else {
          _selected
            ..clear()
            ..add(opt.id);
        }
      }
    });
  }

  /// Mostra a decisão com a resposta gravada no formulário e fora da edição.
  void _show(DecisionView d) {
    _detail = d;
    _fillForm(d);
    _editing = false;
  }

  void _fillForm(DecisionView d) {
    _selected
      ..clear()
      ..addAll(d.selectedOptions);
    _notesController.text = d.notes ?? '';
  }

  Future<void> _resolve({bool? approved}) => _save((d) {
        final notes = _notesController.text.trim();
        return widget.store.resolveDecision(
          d.id,
          selectedOptions: d.kind == 'ALTERNATIVES' ? List<String>.from(_selected) : const [],
          approved: d.kind == 'APPROVAL' ? approved : null,
          notes: notes.isEmpty ? null : notes,
        );
      });

  // O núcleo apaga a resposta ao reabrir, então o formulário volta vazio.
  Future<void> _reopen() => _save((d) => widget.store.reopenDecision(d.id));

  Future<void> _save(Future<DecisionView> Function(DecisionView) action) async {
    final d = _detail;
    if (d == null) return;
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      final updated = await action(d);
      if (!mounted) return;
      setState(() {
        _show(updated);
        _saving = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _saving = false;
      });
    }
  }

  void _startEditing() {
    final d = _detail;
    if (d == null) return;
    setState(() {
      _fillForm(d);
      _editing = true;
    });
  }

  Future<void> _confirmDelete() async {
    final d = _detail;
    if (d == null) return;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Excluir decisão?'),
        content: const Text('A decisão e seus anexos serão removidos deste aparelho e na próxima sincronização.'),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Cancelar')),
          FilledButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Excluir')),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;
    final ok = await widget.store.deleteDecision(d.id);
    if (ok && mounted) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final d = _detail;
    final showForm = d != null && (d.state == 'PENDING' || (d.state == 'DECIDED' && _editing));

    return Scaffold(
      appBar: AppBar(
        title: const Text('Decisão'),
        actions: [
          if (d != null)
            IconButton(
              tooltip: 'Excluir',
              icon: const Icon(Icons.delete_outline),
              onPressed: _saving ? null : _confirmDelete,
            ),
        ],
      ),
      body: _loading
          ? const Center(child: CircularProgressIndicator())
          : d == null
              ? Center(child: Text(_error ?? 'Decisão não encontrada.', style: TextStyle(color: c.muted)))
              : ListView(
                  padding: const EdgeInsets.fromLTRB(16, 8, 16, 32),
                  children: [
                    if (_error != null)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 12),
                        child: Panel(
                          color: c.attentionTint,
                          border: c.attentionTint,
                          child: Text(_error!, style: TextStyle(color: c.attention)),
                        ),
                      ),
                    ..._header(context, d),
                    if (d.context != null && d.context!.isNotEmpty) ...[
                      const SizedBox(height: 16),
                      Panel(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text('CONTEXTO', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: c.muted)),
                            const SizedBox(height: 6),
                            Text(d.context!, style: TextStyle(fontSize: 14, color: c.text2, height: 1.45)),
                          ],
                        ),
                      ),
                    ],
                    if (d.attachments.isNotEmpty) ...[
                      const SizedBox(height: 16),
                      SectionTitle('Anexos · ${d.attachments.length}'),
                      for (final att in d.attachments) ...[
                        if (att.kind == 'MERMAID' && att.contentText != null)
                          MermaidDiagram(code: att.contentText!, label: att.label)
                        else if (att.kind == 'IMAGE')
                          DecisionImageAttachment(attachment: att),
                        const SizedBox(height: 10),
                      ],
                    ],
                    if (d.state == 'DECIDED' && !_editing) ...[
                      const SizedBox(height: 16),
                      _RecordedDecision(decision: d, onEdit: _saving ? null : _startEditing, onReopen: _saving ? null : _reopen),
                    ],
                    if (d.state == 'CANCELLED') ...[
                      const SizedBox(height: 16),
                      Panel(
                        color: c.recessed,
                        child: Text('Esta decisão foi cancelada pelo agente.', style: TextStyle(color: c.muted)),
                      ),
                    ],
                    if (showForm) ..._form(d),
                  ],
                ),
    );
  }

  List<Widget> _header(BuildContext context, DecisionView d) {
    final c = context.arca;
    return [
      Wrap(
        spacing: 8,
        runSpacing: 6,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          StateBadge(state: d.state),
          KindBadge(
            text: d.kind == 'APPROVAL'
                ? 'Aprovar ou rejeitar'
                : d.allowMultiple
                    ? 'Múltipla escolha'
                    : 'Escolha única',
            color: c.text2,
            background: c.recessed,
          ),
          if (d.project != null)
            KindBadge(text: '@${d.project}', color: c.text2, background: c.recessed),
        ],
      ),
      const SizedBox(height: 10),
      Text(d.title, style: const TextStyle(fontSize: 20, fontWeight: FontWeight.w700)),
      const SizedBox(height: 6),
      Text(
        'Aberta por ${d.agent ?? d.createdBy} · ${d.createdLabel}'
        '${d.decidedLabel != null ? ' · respondida ${d.decidedLabel}' : ''}'
        '${d.taskId != null ? ' · tarefa #${d.taskId}' : ''}',
        style: TextStyle(fontSize: 12.5, color: c.muted),
      ),
    ];
  }

  List<Widget> _form(DecisionView d) => [
        const SizedBox(height: 16),
        if (d.kind == 'ALTERNATIVES') ...[
          SectionTitle(
            d.allowMultiple ? 'Alternativas (múltipla escolha)' : 'Alternativas (escolha única ou anotações)',
          ),
          for (final opt in d.options) ...[
            _OptionCard(
              option: opt,
              allowMultiple: d.allowMultiple,
              selected: _selected.contains(opt.id),
              onTap: _saving ? null : () => _toggleOption(opt, d.allowMultiple),
            ),
            const SizedBox(height: 8),
          ],
        ],
        const SizedBox(height: 8),
        TextField(
          controller: _notesController,
          maxLines: 4,
          minLines: 3,
          decoration: InputDecoration(
            labelText: 'Anotações',
            hintText: d.kind == 'ALTERNATIVES'
                ? 'Justificativa ou resposta alternativa livre…'
                : 'Observações opcionais para o agente…',
            border: const OutlineInputBorder(),
          ),
        ),
        const SizedBox(height: 14),
        if (d.kind == 'APPROVAL') _approvalButtons() else _submitButton(),
        if (_editing) ...[
          const SizedBox(height: 8),
          TextButton(
            onPressed: _saving ? null : () => setState(() => _editing = false),
            child: const Text('Cancelar edição'),
          ),
        ],
      ];

  Widget _approvalButtons() => Row(
    children: [
      Expanded(
        child: OutlinedButton(
          onPressed: _saving ? null : () => _resolve(approved: false),
          child: const Text('Rejeitar'),
        ),
      ),
      const SizedBox(width: 10),
      Expanded(
        child: FilledButton(
          onPressed: _saving ? null : () => _resolve(approved: true),
          child: const Text('Aprovar'),
        ),
      ),
    ],
  );

  Widget _submitButton() => ListenableBuilder(
    listenable: _notesController,
    builder: (_, _) {
      final canSubmit = _selected.isNotEmpty || _notesController.text.trim().isNotEmpty;
      return FilledButton(
        onPressed: (_saving || !canSubmit) ? null : () => _resolve(),
        child: const Text('Registrar decisão'),
      );
    },
  );
}

class _RecordedDecision extends StatelessWidget {
  final DecisionView decision;
  final VoidCallback? onEdit;
  final VoidCallback? onReopen;

  const _RecordedDecision({required this.decision, required this.onEdit, required this.onReopen});

  String _optionLabel(String optId) {
    for (final o in decision.options) {
      if (o.id == optId) return o.label;
    }
    return optId;
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Panel(
      color: c.accentTint,
      border: c.accentLine,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text('DECISÃO REGISTRADA', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: c.accent)),
          const SizedBox(height: 8),
          if (decision.kind == 'APPROVAL')
            Text(
              decision.approved == true ? 'Aprovada' : 'Rejeitada',
              style: TextStyle(
                fontSize: 17,
                fontWeight: FontWeight.w700,
                color: decision.approved == true ? c.ok : const Color(0xFFA3261F),
              ),
            )
          else if (decision.selectedOptions.isNotEmpty)
            for (final optId in decision.selectedOptions)
              Padding(
                padding: const EdgeInsets.only(bottom: 4),
                child: Text(
                  '• ${_optionLabel(optId)}',
                  style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w600),
                ),
              )
          else
            Text('Resposta livre via anotações', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600, color: c.accent)),
          if (decision.notes != null && decision.notes!.isNotEmpty) ...[
            const SizedBox(height: 8),
            Container(
              padding: const EdgeInsets.all(10),
              decoration: BoxDecoration(color: c.surface, borderRadius: BorderRadius.circular(8)),
              child: Text(decision.notes!, style: TextStyle(color: c.text2)),
            ),
          ],
          const SizedBox(height: 12),
          Row(
            children: [
              Expanded(
                child: OutlinedButton(
                  onPressed: onEdit,
                  child: const Text('Editar decisão'),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: OutlinedButton(
                  onPressed: onReopen,
                  child: const Text('Reabrir'),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _OptionCard extends StatelessWidget {
  final DecisionOption option;
  final bool allowMultiple;
  final bool selected;
  final VoidCallback? onTap;

  const _OptionCard({required this.option, required this.allowMultiple, required this.selected, required this.onTap});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return InkWell(
      borderRadius: BorderRadius.circular(12),
      onTap: onTap,
      child: Panel(
        color: selected ? c.accentTint : c.surface,
        border: selected ? c.accent : c.line,
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Icon(
              allowMultiple
                  ? (selected ? Icons.check_box : Icons.check_box_outline_blank)
                  : (selected ? Icons.radio_button_checked : Icons.radio_button_off),
              color: selected ? c.accent : c.muted,
              size: 20,
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: Text(option.label, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 15)),
                      ),
                      if (option.recommended)
                        KindBadge(text: 'Recomendada', color: c.accent, background: c.accentTint),
                    ],
                  ),
                  if (option.description != null && option.description!.isNotEmpty) ...[
                    const SizedBox(height: 4),
                    Text(option.description!, style: TextStyle(fontSize: 13, color: c.muted)),
                  ],
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
