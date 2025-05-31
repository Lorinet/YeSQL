import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_code_editor/flutter_code_editor.dart';
import 'package:flutter_context_menu/flutter_context_menu.dart';
import 'package:flutter_highlight/themes/arduino-light.dart';
import 'package:flutter_highlight/themes/dracula.dart';
import 'package:flutter_resizable_container/flutter_resizable_container.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:fluttertoast/fluttertoast.dart';
import 'package:highlight/languages/haskell.dart';
import 'package:highlight/languages/java.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:tabbed_view/tabbed_view.dart';
import 'package:window_manager/window_manager.dart';
import 'package:yesql_studio/app/colors.dart';
import 'package:yesql_studio/app/data_interop.dart';
import 'package:yesql_studio/app/fonts.dart';
import 'package:yesql_studio/app/router.dart';
import 'package:yesql_studio/app/yesqlang.dart';
import 'package:yesql_studio/riverpods/database_query_provider.dart';
import 'package:yesql_studio/ui/button.dart';
import 'package:yesql_studio/ui/popup.dart';
import 'package:yesql_studio/views/studio/toolbar.dart';

import '../../data/data.dart';
import '../../data/server.dart';
import '../../riverpods/server_provider.dart';
import '../../ui/code_pad.dart';
import '../../ui/data_table_ex.dart';
import '../../ui/spacer.dart';

class StudioScreen extends ConsumerStatefulWidget {
  const StudioScreen({super.key});

  @override
  ConsumerState<StudioScreen> createState() => _StudioScreenState();
}

class _StudioScreenState extends ConsumerState<StudioScreen> {
  late TabbedViewController tabbedViewController;
  final FToast ftoast = FToast();

  @override
  void initState() {
    super.initState();
    windowManager.maximize();
    debugPrint("INITSTATE");
    tabbedViewController = TabbedViewController([
      TabData(
        text: "Tab 1",
        leading: codeTabIcon,
        content: codePage(),
        keepAlive: true,
      ),
    ]);
    ftoast.init(context);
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

  Widget codePage() => CodePad(
    code: """
[
    delete_database "students"
    create_database "students"
    use_database "students"
    create_table ("Schools", (integer id >>= key >>= autoincrement, string name))
    create_table ("Parents", (integer id >>= key >>= autoincrement, string name))
    create_table ("Students", (integer id >>= key >>= autoincrement, string name, integer idSchool >>= reference ("Schools", "id")))
    create_table ("StudentsParents", (integer idStudent >>= reference ("Students", "id"), integer idParent >>= reference ("Parents", "id")))
    write_transaction

    let integer n = 100000

    let integer i = 0
    while (i < n) |=> [
        insert ("Schools", ("name": random_name))
        insert ("Parents", ("name": random_name))
        message ("Inserted school + parent: " + i)
        i = i + 1
    ]

    i = 0
    while (i < n) |=> [
        let integer sch = random (0, n)
        let integer par = random (0, n)
        insert ("Students", ("name": random_name, "idSchool": sch))
        insert ("StudentsParents", ("idStudent": i, "idParent": par))
        message ("Inserted student + parent link: " + i)
        i = i + 1
    ]
    commit

    message "Done"
]
go

use_database "screws"
"Screws" >>= select >>= join ("Manufacturers", ("name") -> id == Screws.manufacturer) >>= reduce (("Manufacturers.name") -> (Screws.price >>= maximum, Screws.id >>= count, Screws.price >>= average)) >>= join ("Client", (("name") -> budget > Screws.price.maximum)) >>= collect
go
""",
    dataCallback:
        (header, rows) => createTabWithData(header, rows, false, null, null),
  );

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
      return Center(child: CircularProgressIndicator());
    }
    var codeController = CodeController(
      text: ref.watch(databaseStateMessage),
      language: yesql,
      readOnly: true,
    );
    return Scaffold(
      appBar: Toolbar(server: server.server!, ftoast: ftoast),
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
