import 'json.dart';

class DecisionOption {
  final String id;
  final String label;
  final String? description;
  final bool recommended;

  DecisionOption.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        label = j['label'],
        description = j['description'],
        recommended = j['recommended'] ?? false;
}

class DecisionAttachmentView {
  final int id;
  final String kind; // 'MERMAID' | 'IMAGE'
  final String? label;
  final String? mimeType;
  final String? contentText;
  final String? dataBase64;

  DecisionAttachmentView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        kind = j['kind'],
        label = j['label'],
        mimeType = j['mime_type'],
        contentText = j['content_text'],
        dataBase64 = j['data_base64'];
}

class DecisionSummaryView {
  final int id;
  final String title;
  final String kind; // 'ALTERNATIVES' | 'APPROVAL'
  final bool allowMultiple;
  final String state; // 'PENDING' | 'DECIDED' | 'CANCELLED'
  final String? project;
  final int? taskId;
  final String? taskTitle;
  final String? agent;
  final String createdBy;
  final String createdLabel;
  final String? decidedLabel;
  final int attachmentCount;
  final bool hasMermaid;
  final bool hasImage;
  final bool? approved;
  final int selectedCount;
  final bool hasNotes;

  DecisionSummaryView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        title = j['title'],
        kind = j['kind'],
        allowMultiple = j['allow_multiple'] ?? false,
        state = j['state'],
        project = j['project'],
        taskId = j['task_id'],
        taskTitle = j['task_title'],
        agent = j['agent'],
        createdBy = j['created_by'],
        createdLabel = j['created_label'],
        decidedLabel = j['decided_label'],
        attachmentCount = (j['attachment_count'] as num?)?.toInt() ?? 0,
        hasMermaid = j['has_mermaid'] ?? false,
        hasImage = j['has_image'] ?? false,
        approved = j['approved'],
        selectedCount = (j['selected_count'] as num?)?.toInt() ?? 0,
        hasNotes = j['has_notes'] ?? false;
}

class DecisionView {
  final int id;
  final String title;
  final String? context;
  final String kind;
  final bool allowMultiple;
  final List<DecisionOption> options;
  final String state;
  final List<String> selectedOptions;
  final bool? approved;
  final String? notes;
  final String? project;
  final int? taskId;
  final String? taskTitle;
  final String? agent;
  final String createdBy;
  final String createdLabel;
  final String? decidedLabel;
  final List<DecisionAttachmentView> attachments;

  DecisionView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        title = j['title'],
        context = j['context'],
        kind = j['kind'],
        allowMultiple = j['allow_multiple'] ?? false,
        options = parseList(j['options'] ?? const [], DecisionOption.fromJson),
        state = j['state'],
        selectedOptions = (j['selected_options'] as List? ?? const []).map((e) => '$e').toList(),
        approved = j['approved'],
        notes = j['notes'],
        project = j['project'],
        taskId = j['task_id'],
        taskTitle = j['task_title'],
        agent = j['agent'],
        createdBy = j['created_by'],
        createdLabel = j['created_label'],
        decidedLabel = j['decided_label'],
        attachments = parseList(j['attachments'] ?? const [], DecisionAttachmentView.fromJson);
}
