import 'dart:io';
import 'package:flutter/material.dart';
import 'package:flutter_code_editor/flutter_code_editor.dart';
import 'package:flutter_context_menu/flutter_context_menu.dart';
import 'package:flutter_resizable_container/flutter_resizable_container.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:fluttertoast/fluttertoast.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:tabbed_view/tabbed_view.dart';
import 'package:window_manager/window_manager.dart';
import 'package:yesql_studio/app/colors.dart';
import 'package:yesql_studio/app/data_interop.dart';
import 'package:yesql_studio/app/fonts.dart';
import 'package:yesql_studio/app/yesqlang.dart';
import 'package:yesql_studio/riverpods/database_query_provider.dart';
import 'package:yesql_studio/ui/popup.dart';
import 'package:yesql_studio/views/studio/toolbar.dart';
import 'package:file_picker/file_picker.dart';
import '../../data/data.dart';
import '../../riverpods/server_provider.dart';
import '../../ui/code_pad.dart';
import '../../ui/data_table_ex.dart';
import '../../ui/spacer.dart';
import 'package:path/path.dart' as p;

class StudioScreen extends ConsumerStatefulWidget {
  const StudioScreen({super.key});

  @override
  ConsumerState<StudioScreen> createState() => _StudioScreenState();
}

class _StudioScreenState extends ConsumerState<StudioScreen> {
  late TabbedViewController tabbedViewController;
  final FToast ftoast = FToast();
  // stores the path of the file associated with a tab
  final Map<int, String> _tabFilePaths = {};

  @override
  void initState() {
    super.initState();
    windowManager.maximize();
    debugPrint("INITSTATE");
    tabbedViewController = TabbedViewController([]);
    ftoast.init(context);
  }

  // modified codePage to accept initial content
  Widget codePage({String initialContent = "", String? filePath}) => CodePad(
    code: initialContent,
    dataCallback:
        (header, rows) => createTabWithData(header, rows, false, null, null),
    filePath: filePath, // pass the file path to CodePad
  );

  // handles creating a new .yes file and tab
  Future<void> _createNewYesFileAndTab(BuildContext context, FToast ftoast) async {
    String? fileName = await showDialog<String>(
      context: context,
      builder: (BuildContext dialogContext) {
        String? inputFileName;
        return AlertDialog(
          backgroundColor: AppColors.background,
          title: Text("New .yes File", style: AppFonts.toolbarTitle.copyWith(color: AppColors.darkGreen)),
          content: TextField(
            onChanged: (value) {
              inputFileName = value;
            },
            decoration: InputDecoration(
              hintText: "Enter file name (e.g., my_query.yes)",
              hintStyle: AppFonts.code.copyWith(color: AppColors.gray),
              enabledBorder: OutlineInputBorder(
                borderSide: BorderSide(color: AppColors.darkGreen),
              ),
              focusedBorder: OutlineInputBorder(
                borderSide: BorderSide(color: AppColors.orange),
              ),
            ),
            style: AppFonts.code.copyWith(color: AppColors.black),
          ),
          actions: <Widget>[
            TextButton(
              child: Text("Cancel", style: AppFonts.code.copyWith(color: AppColors.gray)),
              onPressed: () {
                Navigator.of(dialogContext).pop();
              },
            ),
            TextButton(
              child: Text("Create", style: AppFonts.code.copyWith(color: AppColors.darkGreen)),
              onPressed: () {
                if (inputFileName != null && inputFileName!.isNotEmpty) {
                  // Ensure .yes extension
                  if (!inputFileName!.endsWith('.yes')) {
                    inputFileName = '$inputFileName.yes';
                  }
                  Navigator.of(dialogContext).pop(inputFileName);
                } else {
                  ftoast.showToast(
                    child: Popup(
                      success: false,
                      text: "File name cannot be empty.",
                    ),
                  );
                }
              },
            ),
          ],
        );
      },
    );

    if (fileName != null && fileName.isNotEmpty) {
      String? selectedDirectory = await FilePicker.platform.getDirectoryPath();
      if (selectedDirectory == null) {
        ftoast.showToast(
            child: Popup(
              success: false,
              text: "File creation failed",
            ),
        );
        return;
      }
      try {
        final filePath = p.join(selectedDirectory, fileName);
        final file = File(filePath);

        if (await file.exists()) {
          ftoast.showToast(
            child: Popup(
              success: false,
              text: "File '$fileName' already exists. Please choose a different name.",
            ),
          );
          return;
        }

        await file.writeAsString(""); // create an empty file

        final newTabIndex = tabbedViewController.tabs.length;
        tabbedViewController.addTab(
          TabData(
            text: fileName,
            leading: codeTabIcon,
            content: codePage(initialContent: "", filePath: filePath), // pass the file path
            keepAlive: true,
          ),
        );
        tabbedViewController.selectedIndex = newTabIndex;
        _tabFilePaths[newTabIndex] = filePath; // store the file path for the new tab

        ftoast.showToast(
          child: Popup(
            success: true,
            text: "File '$fileName' created and new tab opened!",
          ),
        );
      } catch (e) {
        ftoast.showToast(
          child: Popup(
            success: false,
            text: "Failed to create file: $e",
          ),
        );
      }
    }
  }

  // handles opening an existing .yes file and tab
  Future<void> _openExistingYesFileAndTab(BuildContext context, FToast ftoast) async {
    try {
      FilePickerResult? result = await FilePicker.platform.pickFiles(
        type: FileType.custom,
        allowedExtensions: ['yes'],
      );

      if (result != null && result.files.single.path != null) {
        final String filePath = result.files.single.path!;
        final File file = File(filePath);

        if (!await file.exists()) {
          ftoast.showToast(
            child: Popup(
              success: false,
              text: "Selected file does not exist.",
            ),
          );
          return;
        }

        final String fileContent = await file.readAsString();
        final String fileName = p.basename(filePath);

        // check if a tab for this file is already open
        bool tabAlreadyOpen = false;
        for (int i = 0; i < tabbedViewController.tabs.length; i++) {
          if (_tabFilePaths.containsKey(i) && _tabFilePaths[i] == filePath) {
            tabbedViewController.selectedIndex = i; // select the existing tab
            tabAlreadyOpen = true;
            ftoast.showToast(
              child: Popup(
                success: true,
                text: "File '$fileName' is already open. Switched to existing tab.",
              ),
            );
            break;
          }
        }

        if (!tabAlreadyOpen) {
          final newTabIndex = tabbedViewController.tabs.length;
          tabbedViewController.addTab(
            TabData(
              text: fileName,
              leading: codeTabIcon,
              content: codePage(initialContent: fileContent, filePath: filePath),
              keepAlive: true,
            ),
          );
          tabbedViewController.selectedIndex = newTabIndex;
          _tabFilePaths[newTabIndex] = filePath; // store the file path for the new tab

          ftoast.showToast(
            child: Popup(
              success: true,
              text: "File '$fileName' opened successfully!",
            ),
          );
        }
      } else {
        ftoast.showToast(
          child: Popup(
            success: false,
            text: "File selection cancelled.",
          ),
        );
      }
    } catch (e) {
      ftoast.showToast(
        child: Popup(
          success: false,
          text: "Failed to open file: $e",
        ),
      );
    }
  }

  Widget dataPage(
      List<Signature> header,
      List<List<Data>> rows,
      bool editable,
      String? provenienceDatabase,
      String? provenienceTable,
      ) {
    return DataTableEx(
      header: header,
      rows: rows,
      editable: editable,
      provenienceDatabase: provenienceDatabase,
      provenienceTable: provenienceTable,
    );
  }

  static Widget tabIcon(IconData icon) => Padding(
    padding: const EdgeInsets.only(right: 4),
    child: PhosphorIcon(icon, color: Colors.white, size: 18),
  );

  static Widget? codeTabIcon(BuildContext context, TabStatus status) =>
      tabIcon(PhosphorIconsBold.code);

  static Widget? dataTabIcon(BuildContext context, TabStatus status) =>
      tabIcon(PhosphorIconsBold.table);

  void createTabWithData(
      header,
      rows,
      bool editable,
      String? provenienceDatabase,
      String? provenienceTable,
      ) {
    tabbedViewController.addTab(
      TabData(
        text: "Query Results",
        leading: dataTabIcon,
        content: dataPage(
          header,
          rows,
          editable,
          provenienceDatabase,
          provenienceTable,
        ),
        keepAlive: true,
      ),
    );
    tabbedViewController.selectedIndex = tabbedViewController.tabs.length - 1;
  }

  TabbedViewThemeData tabTheme() {
    TabbedViewThemeData theme = TabbedViewThemeData.classic();
    theme.tab.padding = EdgeInsets.only(left: 10, right: 6, top: 4, bottom: 4);
    theme.tab.margin = EdgeInsets.only(top: 10);
    theme.tab.decoration = BoxDecoration(border: Border());
    theme.tab.highlightedStatus.decoration = BoxDecoration(
      color: AppColors.hoverGreen,
      border: null,
    );
    theme.tab.highlightedStatus.innerBottomBorder = null;
    theme.tab.highlightedStatus.innerTopBorder = null;
    theme.tab.highlightedStatus.decoration = const BoxDecoration(
      color: AppColors.hoverGreen,
    );
    theme.tab.innerBottomBorder = null;
    theme.tab.innerTopBorder = null;
    theme.tab.textStyle = const TextStyle(color: Colors.white, fontSize: 16);
    theme.tab.selectedStatus.padding = EdgeInsets.only(
      left: 10,
      right: 6,
      top: 4,
      bottom: 4,
    );
    theme.tab.selectedStatus.decoration = BoxDecoration(
      color: AppColors.orange,
    );
    theme.tab.selectedStatus.fontColor = Colors.white;
    theme.tab.selectedStatus.hoverButtonBackground = BoxDecoration(
      color: AppColors.hoverOrange,
    );
    theme.tab.selectedStatus.normalButtonColor = Colors.white;
    theme.tab.selectedStatus.hoverButtonColor = Colors.white;
    theme.tab.selectedStatus.hoverButtonColor = Colors.white;
    theme.tab.buttonIconSize = 20;
    theme.tab.buttonsOffset = 10;
    theme.contentArea.padding = EdgeInsets.zero;
    theme.contentArea.decoration = BoxDecoration();
    theme.menu.textStyle = const TextStyle(
      color: AppColors.black,
      fontSize: 16,
    );
    theme.menu.hoverColor = AppColors.superlightGreen;
    theme.menu.dividerColor = AppColors.green;
    theme.menu.border = Border.fromBorderSide(
      BorderSide(width: 1, color: AppColors.green),
    );
    theme.menu.dividerThickness = 1;
    theme.tabsArea.buttonIconSize = 24;
    theme.tabsArea.normalButtonColor = Colors.white;
    theme.tabsArea.buttonsAreaDecoration = BoxDecoration(
      border: Border.fromBorderSide(
        BorderSide(width: 0, color: AppColors.darkGreen),
      ),
    );
    theme.tabsArea.border = Border.fromBorderSide(
      BorderSide(width: 0, color: AppColors.darkGreen),
    );
    theme.tabsArea.buttonsAreaPadding = const EdgeInsets.all(6);
    theme.tabsArea.hoverButtonColor = Colors.white;
    theme.tabsArea.normalButtonBackground = BoxDecoration(
      color: AppColors.darkGreen,
      border: Border.fromBorderSide(
        BorderSide(width: 0, color: AppColors.darkGreen),
      ),
    );
    theme.tabsArea.hoverButtonBackground = BoxDecoration(
      color: AppColors.hoverGreen,
      border: Border.fromBorderSide(
        BorderSide(width: 0, color: AppColors.darkGreen),
      ),
    );
    theme.tabsArea.color = AppColors.darkGreen;
    theme.contentArea.decoration = BoxDecoration(
      color: Colors.white,
      border: Border(right: BorderSide(width: 10, color: AppColors.darkGreen)),
    );
    return theme;
  }

  Future<void> queryTable(String tab) async {
    try {
      ref.read(databaseStateMessage.notifier).setQueryState("");
      String? db = ref.read(selectedDatabase);
      if (db == null) {
        throw "No database selected";
      }
      var result = await ref.read(
        runQuery("use_database \"$db\" >>> select \"$tab\" >>= collect").future,
      );
      var rowDataSet = DataInterop.decodeRows(result);
      createTabWithData(rowDataSet.$1, rowDataSet.$2, true, db, tab);
    } catch (err) {
      ftoast.showToast(child: Popup(success: false, text: err.toString()));
    }
  }

  Future<void> deleteTable(String tab) async {
    try {
      ref.read(databaseStateMessage.notifier).setQueryState("");
      var result = await ref.read(
        runQuery(
          "use_database \"${ref.read(selectedDatabase)}\" >>> delete_table \"$tab\" >>= collect",
        ).future,
      );
      ftoast.showToast(child: Popup(success: true, text: "Table deleted"));
    } catch (err) {
      ftoast.showToast(child: Popup(success: false, text: err.toString()));
    }
  }

  @override
  Widget build(BuildContext context) {
    var server = ref.watch(serverProvider);
    if (server.server == null) {
      return const Center(child: CircularProgressIndicator());
    }
    var codeController = CodeController(
      text: ref.watch(databaseStateMessage),
      language: yesql,
      readOnly: true,
    );
    return Scaffold(
      appBar: Toolbar(
        server: server.server!,
        ftoast: ftoast,
        onCreateNewFile: _createNewYesFileAndTab, // Pass the new method
        onOpenFile: _openExistingYesFileAndTab,
      ),
      body: ResizableContainer(
        direction: Axis.horizontal,
        children: [
          ResizableChild(
            size: ResizableSize.pixels(400),
            divider: ResizableDivider(
              thickness: 10,
              color: AppColors.darkGreen,
            ),
            child: Container(
              decoration: const BoxDecoration(
                border: Border(
                  bottom: BorderSide(width: 10, color: AppColors.darkGreen),
                  top: BorderSide(width: 10, color: AppColors.darkGreen),
                  left: BorderSide(width: 10, color: AppColors.darkGreen),
                ),
              ),
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text("Tables", style: AppFonts.paneTitle),
                  const WidgetSpacer(height: 16),
                  ref
                      .watch(getTables)
                      .when(
                    data:
                        (tables) => Expanded(
                      child: ListView(
                        children:
                        tables
                            .map(
                              (tab) => Material(
                            child: ContextMenuRegion(
                              contextMenu: ContextMenu(
                                entries: [
                                  MenuItem(
                                    label: "Open",
                                    onSelected:
                                        () => queryTable(tab),
                                  ),
                                  MenuItem(
                                    label: "Delete",
                                    onSelected:
                                        () => deleteTable(tab),
                                  ),
                                ],
                              ),
                              child: ListTile(
                                visualDensity:
                                VisualDensity.compact,
                                tileColor: AppColors.background,
                                selectedColor:
                                AppColors.lightGreen,
                                splashColor:
                                AppColors.lightGreen,
                                hoverColor:
                                AppColors.superlightGreen,
                                onTap: () => queryTable(tab),
                                titleTextStyle: AppFonts.code
                                    .copyWith(
                                  color: AppColors.gray,
                                  fontWeight:
                                  FontWeight.w500,
                                  fontSize: 18,
                                ),
                                title: Text(tab),
                              ),
                            ),
                          ),
                        )
                            .toList(),
                      ),
                    ),
                    loading: () => const CircularProgressIndicator(),
                    error: (err, _) {
                      ftoast.showToast(
                        child: Popup(success: false, text: err.toString()),
                      );
                      return Container();
                    },
                  ),
                ],
              ),
            ),
          ),
          ResizableChild(
            divider: ResizableDivider(thickness: 8, color: AppColors.darkGreen),
            child: TabbedViewTheme(
              data: tabTheme(),
              child: ResizableContainer(
                direction: Axis.vertical,
                children: [
                  ResizableChild(
                    divider: ResizableDivider(
                      thickness: 10,
                      color: AppColors.darkGreen,
                    ),
                    child: TabbedView(controller: tabbedViewController),
                  ),
                  ResizableChild(
                    size: ResizableSize.pixels(400),
                    child: Container(
                      decoration: const BoxDecoration(
                        border: Border(
                          bottom: BorderSide(
                            width: 10,
                            color: AppColors.darkGreen,
                          ),
                          right: BorderSide(
                            width: 10,
                            color: AppColors.darkGreen,
                          ),
                        ),
                      ),
                      padding: const EdgeInsets.all(16),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text("Status", style: AppFonts.paneTitle),
                          Expanded(
                            child: CodeTheme(
                              data: CodeThemeData(styles: yesqlCodeTheme),
                              child: SingleChildScrollView(
                                child: CodeField(
                                  controller: codeController,
                                  textStyle: const TextStyle(
                                    fontFamily: "FiraCode",
                                    fontSize: 16,
                                  ),
                                  lineNumbers: false,
                                  wrap: true,
                                  background: AppColors.background,
                                ),
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}