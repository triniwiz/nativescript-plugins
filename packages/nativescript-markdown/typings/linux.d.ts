/** The parts of the NativeScript Linux runtime and @nativescript/core's Linux helpers this plugin uses. */

declare const interop: any;
declare const _GtkTextIter: any;
declare function g_object_new(...args: any[]): any;
declare function g_object_set(...args: any[]): void;
declare function g_free(p: any): void;
declare function g_object_unref(o: any): void;
declare function gtk_accessible_update_property(...args: any[]): void;
declare function gtk_box_new(orientation: number, spacing: number): any;
declare function gtk_box_append(box: any, child: any): void;
declare function gtk_box_remove(box: any, child: any): void;
declare function gtk_box_insert_child_after(box: any, child: any, sibling: any): void;
declare function gtk_button_new_with_label(label: string): any;
declare function gtk_grid_new(): any;
declare function gtk_grid_attach(grid: any, child: any, col: number, row: number, w: number, h: number): void;
declare function gtk_label_new(text: string | null): any;
declare function gtk_label_get_type(): any;
declare function gtk_label_set_markup(label: any, markup: string): void;
declare function gtk_label_set_text(label: any, text: string): void;
declare function gtk_label_set_wrap(label: any, wrap: number): void;
declare function gtk_label_set_wrap_mode(label: any, mode: number): void;
declare function gtk_label_set_xalign(label: any, x: number): void;
declare function gtk_label_set_selectable(label: any, selectable: number): void;
declare function gtk_overlay_new(): any;
declare function gtk_overlay_set_child(overlay: any, child: any): void;
declare function gtk_overlay_add_overlay(overlay: any, child: any): void;
declare function gtk_scrolled_window_new(): any;
declare function gtk_scrolled_window_set_child(sw: any, child: any): void;
declare function gtk_scrolled_window_set_policy(sw: any, h: number, v: number): void;
declare function gtk_scrolled_window_set_propagate_natural_height(sw: any, v: number): void;
declare function gtk_scrolled_window_get_vadjustment(sw: any): any;
declare function gtk_adjustment_get_value(adj: any): number;
declare function gtk_adjustment_get_upper(adj: any): number;
declare function gtk_adjustment_get_page_size(adj: any): number;
declare function gtk_adjustment_set_value(adj: any, v: number): void;
declare function gtk_separator_new(orientation: number): any;
declare function gtk_widget_add_css_class(w: any, c: string): void;
declare function gtk_widget_set_hexpand(w: any, v: number): void;
declare function gtk_widget_set_halign(w: any, v: number): void;
declare function gtk_widget_set_valign(w: any, v: number): void;
declare function gtk_widget_set_margin_bottom(w: any, v: number): void;
declare function gtk_widget_set_margin_top(w: any, v: number): void;
declare function gtk_widget_set_margin_start(w: any, v: number): void;
declare function gtk_widget_set_margin_end(w: any, v: number): void;
declare function gtk_widget_set_size_request(w: any, width: number, height: number): void;
declare function gtk_widget_set_visible(w: any, v: number): void;
declare function gtk_widget_set_can_target(w: any, v: number): void;
declare function gtk_widget_get_clipboard(w: any): any;
declare function gdk_clipboard_set_text(c: any, text: string): void;
declare function gtk_text_view_new(): any;
declare function gtk_text_view_get_buffer(tv: any): any;
declare function gtk_text_view_set_wrap_mode(tv: any, mode: number): void;
declare function gtk_text_view_set_editable(tv: any, v: number): void;
declare function gtk_text_view_set_cursor_visible(tv: any, v: number): void;
declare function gtk_text_buffer_get_bounds(buf: any, s: any, e: any): void;
declare function gtk_text_buffer_get_text(buf: any, s: any, e: any, hidden: number): any;
declare function gtk_text_buffer_set_text(buf: any, text: string, len: number): void;
declare function gtk_text_buffer_get_iter_at_offset(buf: any, iter: any, offset: number): void;
declare function gtk_text_buffer_get_iter_at_mark(buf: any, iter: any, mark: any): void;
declare function gtk_text_buffer_get_insert(buf: any): any;
declare function gtk_text_buffer_get_selection_bounds(buf: any, s: any, e: any): number;
declare function gtk_text_buffer_select_range(buf: any, s: any, e: any): void;
declare function gtk_text_buffer_delete(buf: any, s: any, e: any): void;
declare function gtk_text_buffer_insert(buf: any, iter: any, text: string, len: number): void;
declare function gtk_text_buffer_begin_user_action(buf: any): void;
declare function gtk_text_buffer_end_user_action(buf: any): void;
declare function gtk_text_buffer_begin_irreversible_action(buf: any): void;
declare function gtk_text_buffer_end_irreversible_action(buf: any): void;
declare function gtk_text_buffer_remove_all_tags(buf: any, s: any, e: any): void;
declare function gtk_text_buffer_apply_tag(buf: any, tag: any, s: any, e: any): void;
declare function gtk_text_buffer_get_tag_table(buf: any): any;
declare function gtk_text_tag_new(name: string | null): any;
declare function gtk_text_tag_table_add(table: any, tag: any): number;
declare function gtk_text_iter_get_offset(iter: any): number;

declare module '@nativescript/core/utils/gtk.linux' {
	export function connect(instance: any, signal: string, handler: (...args: any[]) => any, options?: { args?: number; types?: ('pointer' | 'int' | 'uint' | 'double')[]; returnsBool?: boolean }): () => void;
}

declare module '@nativescript/core/ui/styling/gtk-style.linux' {
	export function setWidgetCss(widget: any, slot: string, declarations: string): void;
	export function setWidgetScopedCss(widget: any, slot: string, rules: string): void;
}
